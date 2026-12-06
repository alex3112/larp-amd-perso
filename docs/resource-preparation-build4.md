# Personal build 4: resource preparation

Persistent exact reverse invalidation of descriptor watches, reuse unchanged
descriptor dependency records, opt-in expensive diagnostic event verification,
and last-writer-wins upload planning within each existing copy_send batch.
Aggregate counters stay on in diagnostics builds. Detailed barrier pair/object
maps and diagnostic-only layout validation are opt-in too; the actual texture
layout, ownership and submission state tracking are unchanged. The event index retains the old full
rebuild when invalidation logs overflow. The upload planner does not combine
snapshots across submissions or change their fences or source lifetimes.
The old ordered run scheduler remains available for excessive fragmentation
and LARP_COPY_PLAN=0. Adjacent copies with identical source/destination and
contiguous offsets merge when possible.

Native buffer barriers are allowed only for a complete standalone buffer group
of exact live native WC resources with one complete owned shadow backing,
no readback, no pieces/grid aliases, and UAV-to-UAV/SRV shader access.
Unknown or mixed groups keep their original global path; the barrier lookup
never dereferences the title's object pointer or creates a shadow backing.
LARP_NATIVE_BARRIERS=0 disables this conversion.

GPU_UPLOAD already serves list scratch and some shadow paths. The mixed
CPU/GPU graphics heap has GPU writes and typed placed aliases, and uploaded
objects can be updated while earlier command lists reference the same
resource. Direct CPU writes without versioned backing/late binding or proved
retirement would race in-flight GPU reads. Broader native allocation and
direct uploads require these lifetime and alias contracts, not merely
GPU_UPLOAD support.

Validation: compare same-scene base FPS (no frame generation), submit CPU
time, heap pass time, copy requests/recorded/MB, native/global barriers,
visuals and crashes. Re-enable resource verification to audit missed
events. Tests cover exact overlap, byte-level last-writer behavior and randomized
copy patterns against a byte-by-byte reference.
Windows compile and target runtime tests are required.
