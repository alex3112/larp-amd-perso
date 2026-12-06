# Native memory placement — build 1

This change builds on the existing RAGE hooks, WC allocator reservation, regions ownership and Shadow GPU-only buffer path. It does not replace the UMA compatibility paths globally.

## Admission

For the supported executable hash, only shallow-water simulation ring members made under RVA 0x5D158A0 and gbuf_ring_fill are eligible. The upstream hook table documents GPU-only access after creation. Eligibility additionally requires an owned allocation, no initial CPU data, bind 0x88, no readback mark, WC storage selector, and a nonzero whole-host-page size. All other allocations retain the old behavior. The semantic allocation is scoped to the exact request on its thread, and the WC allocator must actually return a page-aligned unshared range. Its address remains a RAGE allocation and is freed by RAGE as before, but its pages are not committed. The D3D12 buffer is made through the existing canonical GPU-owned path before returning the RAGE object. Admission is confirmed against the real registration, otherwise RAM is restored before return.

Subrange/alias lookup inside a native range selects the original taken owner. CPU Map/tex_lock are refused; an unexpected raw CPU fault cannot silently commit zero-filled pages. The diagnostic hash of the old CPU mirror is not taken for native objects. Existing GPU submission lifetime handling and WC release bookkeeping are retained.

Set LARP_NATIVE_WC=0 to use the original allocation path at startup. The log reports admissions, restored allocations and unexpected explicit CPU accesses. Each admitted allocation's bytes are omitted from the WC live commitment counter; raw faults are left to the existing exception chain.

## Scope and validation

This is an initial functional admission class, not universal native allocation. Generic committed textures, buffers with CPU write windows, arbitrary aliases across allocations, and resources lacking closed CPU-access contracts are not admitted. No change to mips, geometry streaming or readback scheduling. The existing alias pool already uses uncommitted title pages.

Build 1 introduces the personal fork build counter. Compilation and runtime validation on Windows/RDNA2 are required; compare against LARP_NATIVE_WC=0 with identical settings. Verify no unexpected CPU locks, GPU-view refusal, device removal, water regressions, or outstanding native reservations after ring destruction. The unit tests cover whole-page and semantic admission, not execution of game hooks. The regular memory report includes currently omitted native WC bytes and CPU access contract violations. Aliases within a native allocation resolve to its registered owner while that allocation is live; cross-allocation aliases and aliases surviving the original owner are not admitted.
