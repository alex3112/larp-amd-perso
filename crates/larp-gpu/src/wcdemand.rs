//! The title's write-combined heap, committed as it is used.
//!
//! The title commits the whole heap at start (`xmem_init_memtype_heaps`,
//! the console's size for it) and its allocator hands out ranges of it;
//! an allocation that finds no room stops the title at a break. The
//! allocator keeps its books beside the heap, not in it, and takes and
//! frees through two entries of its class (`xmem_extheap_alloc_vfn`,
//! `xmem_extheap_free_vfn`).
//! Nothing of the title's needs a byte of the heap
//! outside a live allocation, and none relies on an allocation's memory
//! being cleared.
//!
//! So the heap is only reserved here ([`on_demand`], asked by
//! `XMemVirtualAlloc`), at a size no quality option reaches, and the two
//! entries are detoured: an allocation's pages are committed when the
//! allocator hands it out ([`allocated`]), and when it is freed the pages
//! no neighbour shares are given back ([`freeing`]). The process then
//! holds what the title has allocated, not the console's worst case.
//!
//! The pages are given back before the allocator hears of the free: until
//! then no other allocation can be handed their range, and one handed a
//! neighbouring range meanwhile commits its own pages again before its
//! caller has the address.
//!
//! On the console a freed range stays readable. A read or write of the
//! heap outside a live allocation (the title's after a free, or one of
//! ours of a buffer just released) faults here; the handler commits the
//! page and has the instruction run again, and the count is in the memory
//! line ([`figures`]).

use std::collections::BTreeMap;
use std::cell::Cell;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_DECOMMIT, VirtualAlloc, VirtualFree};

/// The host's page.
const PAGE: usize = 4096;

/// The title's allocator object for the heap, 0 until [`arm`].
static ALLOCATOR: AtomicUsize = AtomicUsize::new(0);
/// The heap's reservation and the protection its pages are committed with,
/// zeros until [`reserved`].
static RANGE: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
static PROTECT: AtomicUsize = AtomicUsize::new(0);
/// Live allocator ranges. A native range has an address but no CPU backing.
#[derive(Clone, Copy)]
struct Allocation {
    len: usize,
    native: bool,
}
static LIVE: Mutex<BTreeMap<usize, Allocation>> = Mutex::new(BTreeMap::new());

/// One bit per host page. The exception handler must never take LIVE's lock.
static NATIVE_PAGES: OnceLock<Box<[AtomicU64]>> = OnceLock::new();
static NATIVE_BYTES: AtomicU64 = AtomicU64::new(0);
static NATIVE_FAULTS: AtomicU64 = AtomicU64::new(0);
static NATIVE_ENABLED: OnceLock<bool> = OnceLock::new();
thread_local! {
    // Exact allocation requested by the semantic RAGE creation hook, and
    // the address its allocator callback actually handed out.
    static NATIVE_REQUEST: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

/// Only whole, unshared host pages can be left without CPU memory.
pub fn native_size(len: usize) -> bool {
    len != 0 && len.is_multiple_of(PAGE)
}

fn native_enabled() -> bool {
    NATIVE_PAGES.get().is_some()
        && *NATIVE_ENABLED.get_or_init(|| std::env::var("LARP_NATIVE_WC").map_or(true, |v| v != "0"))
}

/// Scope the allocation to the exact RAGE creator. Other allocations on
/// the thread, and all other allocator objects, retain their old policy.
pub fn native_allocation(len: usize, alloc: impl FnOnce(u64) -> u64) -> u64 {
    if !native_enabled() || !native_size(len) {
        return alloc(16);
    }
    let previous = NATIVE_REQUEST.with(|r| r.replace(Some((len, 0))));
    let address = alloc(PAGE as u64);
    let request = NATIVE_REQUEST.with(|r| r.replace(previous));
    if let Some((_, marked)) = request
        && marked != 0 && marked != address as usize
    {
        confirm(marked, false);
    }
    address
}

fn native_word(at: usize) -> Option<(&'static AtomicU64, u64)> {
    if !in_range(at) {
        return None;
    }
    let page = (at - RANGE[0].load(Relaxed)) / PAGE;
    let word = NATIVE_PAGES.get()?.get(page / 64)?;
    Some((word, 1u64 << (page % 64)))
}

pub fn native_page(at: usize) -> bool {
    native_word(at).is_some_and(|(word, bit)| word.load(std::sync::atomic::Ordering::Acquire) & bit != 0)
}

fn mark_native(at: usize, len: usize, set: bool) {
    for page in (at..at + len).step_by(PAGE) {
        let (word, bit) = native_word(page).expect("native allocation outside its reservation");
        if set {
            word.fetch_or(bit, std::sync::atomic::Ordering::Release);
        } else {
            word.fetch_and(!bit, std::sync::atomic::Ordering::Release);
        }
    }
}

/// The allocator's canonical range for a native address. No lock is taken
/// on the overwhelmingly common non-native path.
pub(crate) fn native_owner(at: usize) -> Option<(usize, usize)> {
    if !native_page(at) {
        return None;
    }
    let live = live();
    let (&start, a) = live.range(..=at).next_back()?;
    (a.native && at < start + a.len).then_some((start, start + a.len))
}

/// Finish admission before returning the resource to RAGE. If its normal
/// registration/host allocation was refused, restore the original RAM
/// path before the title can see the address.
pub(crate) fn confirm(at: usize, admitted: bool) {
    if !native_page(at) {
        return;
    }
    let mut live = live();
    let Some(a) = live.get_mut(&at).filter(|a| a.native) else { return };
    if admitted {
        tracing::info!(address = format_args!("{at:#x}"), bytes = a.len,
            live_bytes = NATIVE_BYTES.load(Relaxed), "native WC: GPU-only buffer admitted without RAM backing");
        return;
    }
    let started = std::time::Instant::now();
    let done = unsafe { VirtualAlloc(at as *const _, a.len, MEM_COMMIT, PROTECT.load(Relaxed) as u32) };
    COUNTS[COMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
    COUNTS[COMMITS].fetch_add(1, Relaxed);
    if done.is_null() {
        tracing::error!(address = format_args!("{at:#x}"), bytes = a.len,
            "native WC: failed to restore RAM before returning a refused allocation");
        std::process::abort();
    }
    mark_native(at, a.len, false);
    a.native = false;
    NATIVE_BYTES.fetch_sub(a.len as u64, Relaxed);
    let now = COUNTS[0].fetch_add(a.len as u64, Relaxed) + a.len as u64;
    COUNTS[1].fetch_max(now, Relaxed);
    tracing::warn!(address = format_args!("{at:#x}"), bytes = a.len, "native WC: admission refused, RAM restored");
}

/// Physical backing omitted now, and CPU access contract violations since start.
pub(crate) fn native_figures() -> (u64, u64) {
    (NATIVE_BYTES.load(Relaxed), NATIVE_FAULTS.load(Relaxed))
}

/// A native GPU-only allocation cannot be exposed as a CPU pointer. Its
/// old bytes would not represent the GPU's latest contents.
pub fn deny_cpu_access(at: usize) -> bool {
    if !native_page(at) {
        return false;
    }
    NATIVE_FAULTS.fetch_add(1, Relaxed);
    tracing::error!(address = format_args!("{at:#x}"), "native WC: unexpected CPU access to a GPU-only buffer");
    true
}
/// Bytes committed now and at most, pages committed by the handler, and
/// commits the host refused; then, since [`figures`] last took them, the
/// commits of [`allocated`], nanoseconds in them, the decommits of
/// [`freeing`] and nanoseconds in them (each under the live allocations'
/// lock, in every build).
static COUNTS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
const COMMITS: usize = 4;
const COMMIT_NS: usize = 5;
const DECOMMITS: usize = 6;
const DECOMMIT_NS: usize = 7;
/// Frames presented when [`figures`] last took the per-frame counts.
static FIGURES_FRAME: AtomicU64 = AtomicU64::new(0);

/// The detours on the allocator's entries are in place for the allocator
/// object at `allocator`: from now on the heap's reservation is not
/// committed. Call before the title runs.
pub fn arm(allocator: usize) {
    ALLOCATOR.store(allocator, Relaxed);
}

/// Whether a reservation with these arguments of `XMemVirtualAlloc` is the
/// heap's and is to be made without its commit.
pub fn on_demand(kind: u32, flags: u64, protect: u32) -> bool {
    ALLOCATOR.load(Relaxed) != 0 && crate::regions::is_wc_heap(kind, flags, protect)
}

/// The heap was reserved at `[base, base + len)`, its pages to be
/// committed with the host protection `protect`.
pub fn reserved(base: usize, len: usize, protect: u32) {
    PROTECT.store(protect as usize, Relaxed);
    RANGE[1].store(base + len, Relaxed);
    RANGE[0].store(base, Relaxed);
    let words = len.div_ceil(PAGE).div_ceil(64);
    let _ = NATIVE_PAGES.set((0..words).map(|_| AtomicU64::new(0)).collect::<Vec<_>>().into_boxed_slice());
    install();
}

fn in_range(at: usize) -> bool {
    let base = RANGE[0].load(Relaxed);
    base != 0 && base <= at && at < RANGE[1].load(Relaxed)
}

fn live() -> std::sync::MutexGuard<'static, BTreeMap<usize, Allocation>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The allocator object `allocator` handed out `[at, at + len)`: its pages
/// are committed before the caller has the address.
pub fn allocated(allocator: usize, at: usize, len: usize) {
    if at == 0 || allocator != ALLOCATOR.load(Relaxed) || !in_range(at) {
        return;
    }
    let len = len.max(1);
    let (from, to) = (at & !(PAGE - 1), (at + len).next_multiple_of(PAGE));
    let mut live = live();
    // Exact allocator and size, full pages, and no existing allocation
    // overlapping them. A stale access may have committed free pages;
    // decommit them before returning the native address.
    let requested = NATIVE_REQUEST.with(|r| r.get() == Some((len, 0)));
    let unshared = live.range(..=at).next_back().is_none_or(|(&a, n)| a + n.len <= at)
        && live.range(at..).next().is_none_or(|(&a, _)| at + len <= a);
    let mut native = requested && at == from && at + len == to && native_size(len)
        && to <= RANGE[1].load(Relaxed) && unshared;
    if native {
        mark_native(at, len, true);
        native = unsafe { VirtualFree(at as *mut _, len, MEM_DECOMMIT) } != 0;
        if !native {
            mark_native(at, len, false);
        }
    }
    live.insert(at, Allocation { len, native });
    if native {
        NATIVE_REQUEST.with(|r| r.set(Some((len, at))));
        NATIVE_BYTES.fetch_add(len as u64, Relaxed);
        return;
    }
    let started = std::time::Instant::now();
    // SAFETY: pages of the heap's reservation; committing a committed page
    // leaves it as it is.
    let done = unsafe { VirtualAlloc(from as *const _, to - from, MEM_COMMIT, PROTECT.load(Relaxed) as u32) };
    COUNTS[COMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
    COUNTS[COMMITS].fetch_add(1, Relaxed);
    if done.is_null() {
        let error = std::io::Error::last_os_error();
        COUNTS[3].fetch_add(1, Relaxed);
        tracing::error!(at = format_args!("{at:#x}"), len, %error, "write-combined heap: an allocation's pages could not be committed");
        return;
    }
    let now = COUNTS[0].fetch_add((to - from) as u64, Relaxed) + (to - from) as u64;
    COUNTS[1].fetch_max(now, Relaxed);
}

/// The allocator object `allocator` is about to free the allocation at
/// `at`: the pages no live neighbour shares are given back.
pub fn freeing(allocator: usize, at: usize) {
    if at == 0 || allocator != ALLOCATOR.load(Relaxed) || !in_range(at) {
        return;
    }
    let mut live = live();
    let Some(allocation) = live.remove(&at) else {
        return;
    };
    let len = allocation.len;
    if allocation.native {
        mark_native(at, len, false);
        NATIVE_BYTES.fetch_sub(len as u64, Relaxed);
        return;
    }
    let below = live.range(..at).next_back().map_or(0, |(&a, n)| a + n.len);
    let above = live.range(at..).next().map_or(usize::MAX, |(&a, _)| a);
    let from = (at & !(PAGE - 1)).max(below.next_multiple_of(PAGE));
    let to = (at + len).next_multiple_of(PAGE).min(above & !(PAGE - 1));
    // What the commit counted and this does not give back stays counted
    // with the neighbours that share it: the figure is pages, not bytes
    // asked for, and a page two allocations share was counted by each.
    COUNTS[0].fetch_sub(((at + len).next_multiple_of(PAGE) - (at & !(PAGE - 1))) as u64, Relaxed);
    if from < to {
        let started = std::time::Instant::now();
        // SAFETY: whole pages of the heap's reservation that no live
        // allocation reaches; the allocator has not freed the range yet,
        // so none is handed it meanwhile.
        unsafe { VirtualFree(from as *mut _, to - from, MEM_DECOMMIT) };
        COUNTS[DECOMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
        COUNTS[DECOMMITS].fetch_add(1, Relaxed);
    }
}

/// Bytes of the heap committed for live allocations now and at most (a
/// page two allocations share counted for each), pages the handler
/// committed for an access outside a live allocation, and commits the host
/// refused; then per frame since the last call, commits, milliseconds in
/// them, decommits and milliseconds in them. `None` while the heap is the
/// title's own commit.
pub(crate) fn figures() -> Option<([u64; 4], [f64; 4])> {
    if RANGE[0].load(Relaxed) == 0 {
        return None;
    }
    let now = crate::queue::presented();
    let frames = now.saturating_sub(FIGURES_FRAME.swap(now, Relaxed)).max(1) as f64;
    let per_frame = [COMMITS, COMMIT_NS, DECOMMITS, DECOMMIT_NS].map(|i| {
        let n = COUNTS[i].swap(0, Relaxed) as f64 / frames;
        if i == COMMIT_NS || i == DECOMMIT_NS { n / 1e6 } else { n }
    });
    Some((std::array::from_fn(|i| COUNTS[i].load(Relaxed)), per_frame))
}

/// Installs the handler for an access of the heap outside a live
/// allocation, once.
fn install() {
    use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, NTSTATUS};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
    };
    unsafe extern "system" fn outside(info: *mut EXCEPTION_POINTERS) -> i32 {
        // SAFETY: the system passes the exception being dispatched.
        let r = unsafe { &*(*info).ExceptionRecord };
        if r.ExceptionCode != EXCEPTION_ACCESS_VIOLATION as NTSTATUS || r.NumberParameters < 2 {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let (what, at) = (r.ExceptionInformation[0], r.ExceptionInformation[1]);
        if what > 1 || !in_range(at) {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        // A live GPU-only page must not be silently materialized as
        // zero-filled RAM: that would expose stale data to the title.
        if native_page(at) {
            NATIVE_FAULTS.fetch_add(1, Relaxed);
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let page = at & !(PAGE - 1);
        // SAFETY: a page of the heap's reservation. No lock is taken: a
        // free giving the same page back at this moment leaves it to fault
        // once more.
        if unsafe { VirtualAlloc(page as *const _, PAGE, MEM_COMMIT, PROTECT.load(Relaxed) as u32) }.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        if COUNTS[2].fetch_add(1, Relaxed) < 8 {
            tracing::warn!(
                at = format_args!("{at:#x}"),
                code = format_args!("{:#x}", r.ExceptionAddress as usize),
                write = what == 1,
                "write-combined heap: an access outside a live allocation, its page committed"
            );
        }
        EXCEPTION_CONTINUE_EXECUTION
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: a handler that reads the record it is given and commits
    // memory of ours.
    ONCE.call_once(|| unsafe {
        AddVectoredExceptionHandler(1, Some(outside));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_requires_whole_host_pages() {
        assert!(!native_size(0));
        assert!(!native_size(PAGE - 1));
        assert!(native_size(PAGE));
        assert!(native_size(3 * PAGE));
        assert!(!native_size(PAGE + 16));
    }
}
