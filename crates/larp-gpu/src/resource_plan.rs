//! Persistent resource dependency index and immutable upload planning.
//! The optimizations preserve existing ownership, publication and fence
//! semantics. Validation sweeps are optional; correctness-critical events
//! and fallback full invalidation are not.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

pub(crate) fn verify_events() -> bool {
    static VERIFY: OnceLock<bool> = OnceLock::new();
    *VERIFY.get_or_init(|| {
        let enabled = std::env::var_os("LARP_VERIFY_RESOURCE_EVENTS").is_some_and(|v| v == "1");
        tracing::info!(enabled, "resource plan: expensive event verification (LARP_VERIFY_RESOURCE_EVENTS)");
        enabled
    })
}

type Range = (u64, u64);
const PAGE: u64 = 65536;
const MAX_PAGES: u64 = 16;

fn pages((from, to): Range) -> Option<(u64, u64)> {
    (from < to).then(|| (from / PAGE, (to - 1) / PAGE))
}

/// Short watches use a sparse reverse page index. Large watches are stored
/// once, not expanded over potentially gigabytes. Exact overlap is always
/// checked after selecting candidates.
#[derive(Default)]
pub(crate) struct WatchIndex {
    slots: HashMap<Range, BTreeSet<u32>>,
    pages: BTreeMap<u64, HashSet<Range>>,
    wide: HashSet<Range>,
}

impl WatchIndex {
    pub(crate) fn insert(&mut self, range: Range, slot: u32) {
        let entry = self.slots.entry(range).or_default();
        let first = entry.is_empty();
        entry.insert(slot);
        if !first { return; }
        match pages(range) {
            Some((a, b)) if b - a < MAX_PAGES => {
                for page in a..=b {
                    self.pages.entry(page).or_default().insert(range);
                }
            }
            Some(_) => { self.wide.insert(range); }
            None => {}
        }
    }

    pub(crate) fn remove(&mut self, range: Range, slot: u32) {
        let Some(entry) = self.slots.get_mut(&range) else { return };
        entry.remove(&slot);
        if !entry.is_empty() { return; }
        self.slots.remove(&range);
        match pages(range) {
            Some((a, b)) if b - a < MAX_PAGES => {
                for page in a..=b {
                    if let Some(watches) = self.pages.get_mut(&page) {
                        watches.remove(&range);
                        if watches.is_empty() { self.pages.remove(&page); }
                    }
                }
            }
            Some(_) => { self.wide.remove(&range); }
            None => {}
        }
    }

    /// Changes are sorted and joined by the caller. A wide invalidation
    /// iterates existing page keys, not every virtual page in its range.
    pub(crate) fn affected(&self, changes: &[Range], out: &mut Vec<u32>) {
        let mut seen = HashSet::new();
        for &change in changes {
            let Some((a, b)) = pages(change) else { continue };
            for (_, watches) in self.pages.range(a..=b) {
                for &watch in watches {
                    if watch.0 < change.1 && change.0 < watch.1 && seen.insert(watch) {
                        if let Some(slots) = self.slots.get(&watch) {
                            out.extend(slots.iter().copied());
                        }
                    }
                }
            }
        }
        for &watch in &self.wide {
            let k = changes.partition_point(|r| r.1 <= watch.0);
            if changes.get(k).is_some_and(|r| r.0 < watch.1) {
                if let Some(slots) = self.slots.get(&watch) {
                    out.extend(slots.iter().copied());
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CopyPart {
    pub index: usize,
    pub skip: u64,
    pub len: u64,
}

/// Immutable source snapshots; destinations do not alias one another.
/// Visit writes backwards, retaining only bytes not replaced by a later
/// write. Output disjoint destination intervals in address order. Thus
/// one copy list suffices without weakening any inter-submission fence.
/// Return None for invalid input or excessive fragmentation; caller
/// retains the original ordered-run implementation in that case.
pub(crate) fn copy_plan_by(n: usize, get: impl Fn(usize) -> (usize, u64, u64)) -> Option<Vec<CopyPart>> {
    static ON: OnceLock<bool> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("LARP_COPY_PLAN").is_none_or(|v| v != "0")) { return None; }
    plan_by(n, get)
}

#[cfg(test)]
fn plan(copies: &[(usize, u64, u64)]) -> Option<Vec<CopyPart>> {
    plan_by(copies.len(), |i| copies[i])
}

fn plan_by(n: usize, get: impl Fn(usize) -> (usize, u64, u64)) -> Option<Vec<CopyPart>> {
    thread_local! {
        static SCRATCH: std::cell::RefCell<(Vec<(usize, u64, u64, usize)>, Vec<u64>)> =
            const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
    }
    SCRATCH.with(|cell| {
        let (items, joined) = &mut *cell.borrow_mut();
        items.clear();
        joined.clear();
        let result = (|| {
            for i in 0..n {
                let (resource, start, len) = get(i);
                if len != 0 { items.push((resource, start, start.checked_add(len)?, i)); }
            }
            // Announcements already in nonoverlapping destination order
            // need no sorting or interval subtraction.
            if items.windows(2).all(|w| w[0].0 < w[1].0
                || (w[0].0 == w[1].0 && w[0].2 <= w[1].1))
            {
                return Some(items.iter().map(|&(_, start, end, index)| CopyPart {
                    index, skip: 0, len: end - start,
                }).collect());
            }
            items.sort_unstable_by_key(|&(resource, start, _, _)| (resource, start));
            let mut parts = Vec::with_capacity(items.len());
            let limit = n.saturating_mul(2).max(16);
            let mut first = 0;
            let mut covered = BTreeMap::<u64, u64>::new();
            while first < items.len() {
                let (resource, start, mut end, index) = items[first];
                let mut last = first + 1;
                while last < items.len() && items[last].0 == resource && items[last].1 < end {
                    end = end.max(items[last].2);
                    last += 1;
                }
                if last == first + 1 {
                    parts.push(CopyPart { index, skip: 0, len: end - start });
                } else if items[first..last].iter().all(|x| x.1 == start && x.2 == end) {
                    // Repeated snapshots of the very same span: the last
                    // announcement is its complete last-byte writer.
                    let index = items[first..last].iter().map(|x| x.3).max()?;
                    parts.push(CopyPart { index, skip: 0, len: end - start });
                } else {
                    covered.clear();
                    let cluster = &mut items[first..last];
                    cluster.sort_unstable_by(|a, b| b.3.cmp(&a.3));
                    for &(_, start, end, index) in cluster.iter() {
                        let mut at = start;
                        if let Some((_, &past)) = covered.range(..=start).next_back() { at = at.max(past); }
                        for (&a, &b) in covered.range(start..end) {
                            if at >= end { break; }
                            if a > at { parts.push(CopyPart { index, skip: at - start, len: a - at }); }
                            at = at.max(b);
                        }
                        if at < end { parts.push(CopyPart { index, skip: at - start, len: end - at }); }
                        if parts.len() > limit { return None; }
                        let (mut a, mut b) = (start, end);
                        if let Some((&previous, &past)) = covered.range(..=a).next_back() {
                            if past >= a { a = previous; b = b.max(past); }
                        }
                        joined.clear();
                        joined.extend(covered.range(a..=b).map(|(&x, _)| x));
                        for &x in joined.iter() {
                            if let Some(y) = covered.remove(&x) { b = b.max(y); }
                        }
                        covered.insert(a, b);
                    }
                }
                if parts.len() > limit { return None; }
                first = last;
            }
            parts.sort_unstable_by_key(|p| {
                let (resource, start, _) = get(p.index);
                (resource, start + p.skip)
            });
            Some(parts)
        })();
        use crate::host::Reuse;
        items.reuse();
        joined.reuse();
        result
    })
}

static SAVED_WORK: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
pub(crate) fn table_reused(entries: u64) {
    SAVED_WORK[0].fetch_add(1, Relaxed);
    SAVED_WORK[1].fetch_add(entries, Relaxed);
}
pub(crate) fn empty_list_omitted() { SAVED_WORK[2].fetch_add(1, Relaxed); }
pub(crate) fn heap_copy_joined() { SAVED_WORK[3].fetch_add(1, Relaxed); }
pub(crate) fn barriers_joined(n: u64) {
    if n != 0 { SAVED_WORK[4].fetch_add(n, Relaxed); }
}

static UPLOAD_WAVES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
pub(crate) fn heap_snapshot(bytes: u64) {
    UPLOAD_WAVES[0].fetch_add(1, Relaxed);
    UPLOAD_WAVES[1].fetch_add(bytes, Relaxed);
}
pub(crate) fn heap_packed(bytes: u64, copies: u64) {
    UPLOAD_WAVES[2].fetch_add(bytes, Relaxed);
    UPLOAD_WAVES[3].fetch_add(copies, Relaxed);
}
pub(crate) fn early_upload_wave() { UPLOAD_WAVES[4].fetch_add(1, Relaxed); }

static COPIES: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
pub(crate) fn copy_counts(requests: u64, bytes: u64, recorded: u64, sent: u64) {
    for (counter, value) in COPIES.iter().zip([requests, bytes, recorded, sent]) {
        counter.fetch_add(value, Relaxed);
    }
}

static BARRIERS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
pub(crate) fn barrier_counts(global: u64, native: u64) {
    BARRIERS[0].fetch_add(global, Relaxed);
    BARRIERS[1].fetch_add(native, Relaxed);
}
pub(crate) fn report(frames: f64) {
    let [tables, entries, empty_lists, heap_joins, barrier_joins] =
        SAVED_WORK.each_ref().map(|v| v.swap(0, Relaxed) as f64 / frames.max(1.0));
    tracing::debug!(tables, entries, empty_lists, heap_joins, barrier_joins,
        "resource plan: recording work eliminated per frame");
    let [snapshots, captured, packed, commands, early] =
        UPLOAD_WAVES.each_ref().map(|v| v.swap(0, Relaxed) as f64 / frames.max(1.0));
    tracing::debug!(snapshots, captured_mb = captured / 1e6, packed_mb = packed / 1e6,
        commands, early, "resource plan: heap upload waves per frame");
    let b = BARRIERS.each_ref().map(|v| v.swap(0, Relaxed) as f64 / frames.max(1.0));
    if b[0] != 0.0 || b[1] != 0.0 {
        tracing::debug!(global = b[0], native = b[1], "resource plan: barriers per frame");
    }
    let c = COPIES.each_ref().map(|v| v.swap(0, Relaxed) as f64 / frames.max(1.0));
    if c[0] != 0.0 {
        tracing::debug!(requested = c[0], requested_mb = c[1] / 1e6,
            recorded = c[2], recorded_mb = c[3] / 1e6,
            "resource plan: copy requests and recorded commands per frame");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watches_are_exact_and_survive_shared_slots() {
        let mut w = WatchIndex::default();
        w.insert((10, 20), 1);
        w.insert((10, 20), 2);
        w.insert((20, 40), 3);
        w.insert((0, 100 * PAGE), 4);
        w.remove((10, 20), 1);
        let mut out = vec![];
        w.affected(&[(15, 20), (20 + PAGE, 21 + PAGE)], &mut out);
        out.sort_unstable();
        assert_eq!(out, vec![2, 4]);
        w.remove((10, 20), 2);
        out.clear();
        w.affected(&[(15, 20)], &mut out);
        assert_eq!(out, vec![4]);
    }

    #[test]
    fn many_overlap_patterns_match_byte_reference() {
        let mut seed = 0x7ab5_0123_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 32
        };
        for _ in 0..2000 {
            let copies: Vec<_> = (0..(next() % 64))
                .map(|_| ((next() % 4) as usize, next() % 96, next() % 32 + 1))
                .collect();
            let Some(parts) = plan(&copies) else { continue };
            let mut reference = BTreeMap::new();
            for (i, &(resource, start, len)) in copies.iter().enumerate() {
                for at in start..start + len {
                    reference.insert((resource, at), i);
                }
            }
            let mut actual = BTreeMap::new();
            for p in parts {
                let (resource, start, len) = copies[p.index];
                assert!(p.len > 0 && p.skip + p.len <= len);
                for at in start + p.skip..start + p.skip + p.len {
                    assert!(actual.insert((resource, at), p.index).is_none());
                }
            }
            assert_eq!(actual, reference);
        }
        assert!(plan(&[(1, u64::MAX, 1)]).is_none());
    }

    #[test]
    fn packed_disjoint_and_repeated_spans_keep_exact_last_writer() {
        let c = [(1, 0, 3), (1, 3, 5), (2, 0, 1)];
        assert_eq!(plan(&c).unwrap(), vec![
            CopyPart { index: 0, skip: 0, len: 3 },
            CopyPart { index: 1, skip: 0, len: 5 },
            CopyPart { index: 2, skip: 0, len: 1 },
        ]);
        let c = [(1, 8, 7), (2, 8, 7), (1, 8, 7), (1, 8, 7)];
        assert_eq!(plan(&c).unwrap(), vec![
            CopyPart { index: 3, skip: 0, len: 7 },
            CopyPart { index: 1, skip: 0, len: 7 },
        ]);
    }

    #[test]
    fn copies_keep_last_byte_writer_and_separate_destinations() {
        let c = [(1, 0, 10), (1, 3, 4), (2, 3, 4), (1, 6, 8), (1, 0, 1)];
        let parts = plan(&c).unwrap();
        let mut expected = BTreeMap::new();
        let mut actual = BTreeMap::new();
        for (i, &(resource, start, len)) in c.iter().enumerate() {
            for at in start..start + len { expected.insert((resource, at), i); }
        }
        for p in parts {
            let (resource, start, _) = c[p.index];
            for at in start + p.skip..start + p.skip + p.len {
                assert!(actual.insert((resource, at), p.index).is_none());
            }
        }
        assert_eq!(actual, expected);
    }
}
