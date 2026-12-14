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

### Clean snapshot aa58488 on 2026-12-14

Run `cargo bench --locked -p openkernel-bench --benches` or trigger the
Performance samples workflow manually. Same machine, one-minute load
12.90 at start. Seven timed runs per row after warm-up. Zero failures.

| Workload | Median ms | Range ms | Throughput |
| --- | ---: | ---: | ---: |
| XT save | 181.011 | 179.774–184.301 | 23.795 MiB/s |
| XT load | 179.162 | 177.468–180.374 | 24.040 MiB/s |
| XT round trip | 359.429 | 358.522–369.868 | 2.782 models/s |
| STEP save | 134.420 | 132.274–157.653 | 42.525 MiB/s |
| STEP load | 186.770 | 182.612–404.781 | 30.606 MiB/s |
| STEP round trip | 331.797 | 314.058–350.961 | 3.014 models/s |
| Box union reference ×100 | 19.970 | 19.466–32.859 | 5,007 ops/s |
| Box difference reference ×100 | 12.454 | 12.255–19.027 | 8,030 ops/s |
| Box intersection reference ×100 | 5.597 | 5.442–5.800 | 17,866 ops/s |
| Planar reference mesh | 92.749 | 92.617–97.999 | 132,486 triangles/s |

The final four rows time independent **test implementations** in
`openkernel-corpus`. They do not measure the production boolean or
tessellation algorithms. The box cases use two side-2 blocks offset by
(1, 1, 1), aligned to the coordinate axes. Inputs are prebuilt. Each
operation produces checked topology, and every volume is checked outside
the timer against 15, 7 or 1. The planar mesh case includes checking and
extracting the 6,144 quad faces plus generating 12,288 triangles. The area
must be 6. These narrow cases do not establish relative kernel performance.

## XT lookup experiment · 2026-12-14

Release builds of 34e2c45 and the same tree with only the XT changes in
35f2deb. This isolates the lookup change from the concurrent core edits
in ec489d7. Same machine, 6,144-face cube and validation as above. Five
pairs, baseline first in each pair, seven timed samples per operation per
run. Values are the median of run medians with their min–max in ms.

| Operation | Baseline | Direct lookup with sparse fallback | Time reduction |
| --- | --- | --- | --- |
| Save | 119.300 (114.640–122.539) | 108.843 (108.063–112.181) | 8.8% |
| Load | 118.113 (113.024–121.609) | 97.191 (95.351–99.174) | 17.7% |
| Round trip | 237.021 (233.204–242.281) | 204.599 (203.214–209.421) | 13.7% |

The new build had a lower median in every pair. File IDs above the record
count use a hash set. The test model has dense IDs and says little about
sparse workloads. Body and file-link checks remain enabled. A separate
instrumented trace suggested body checking alone accounted for about
half the time on the original build. Machine load varied substantially
(an earlier exploratory pair had baseline save at 179.467 ms and the next
at 121.521 ms). The table uses a fresh complete series, with one-minute
load average 16.49 at launch. Treat the differences as local observations.
