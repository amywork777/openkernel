# OpenKernel measurements

## XT text baseline

Measure single-thread wall time to encode, decode and round-trip one
connected solid in memory. Use a release build with one warm-up, then
seven interleaved samples per task. A grid of N by N quads on each side
of a unit cube gives 6N² faces, 12N² edges and 6N² + 2 shared vertices.
The benchmark times public APIs including validation. Fixture construction,
comparison and final output destruction are outside the timer. Every save
must be byte-identical and every decoded body must compare equal by ID.
An error aborts the run. No file or network I/O is timed.

Run `cargo bench --locked -p openkernel-bench --bench xt_large`.
Set `XT_GRID` to override the default of 32.

### 2026-12-14 baseline

Revision b4630e3 plus this benchmark. Apple silicon arm64, 14 logical
CPUs, Rust 1.95.0. Machine load averaged 16.44 over the preceding minute.
These are local observations under load. No profiler attribution or
cross-kernel performance conclusion is implied.

| Task | Median ms | Range ms | Throughput |
| --- | ---: | ---: | ---: |
| Save | 177.747 | 173.567–179.204 | 24.232 MiB/s |
| Load | 174.808 | 173.537–175.278 | 24.639 MiB/s |
| Save and load | 352.689 | 349.307–360.785 | 2.835 models/s |

6,144 faces, 4,516,332 bytes, zero errors. No comparable public Parasolid
or OCCT timing was identified for this exact workload. Boolean throughput
and tessellation require the corresponding modeling APIs.

### STEP subset, 2026-12-14

Run `cargo bench --locked -p openkernel-bench --bench step_large`.
Same grid and sampling protocol as XT. SI metre units, AP214 label.
Every import checks the census and unit volume, since STEP exchange
can renumber entities. Model size 5,993,892 bytes, zero errors. The
one-minute machine load was 33.41. This run included Fable's pending
transform changes on ba23199, so the numbers are provisional.

| Task | Median ms | Range ms | Throughput |
| --- | ---: | ---: | ---: |
| Save | 131.124 | 130.728–133.434 | 43.594 MiB/s |
| Load | 182.317 | 180.195–187.933 | 31.353 MiB/s |
| Save and load | 314.113 | 311.809–366.782 | 3.184 models/s |
