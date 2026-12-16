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

## Scaling on larger closed shells · 2026-12-14

Clean b533ae5 release snapshot on the same 14-core arm64 machine, Rust
1.95.0. Each row gives the median of seven measured calls after warm-up
and the observed range in ms. The STEP and XT tests ran sequentially with
the same verification as above. One-minute system load at launch was
8.54 and 8.61 for the two sizes. The checker-only run used b533ae5 plus
the new check_large target, with load 11.78. Every verification passed.

| Operation | 6,144 faces | 24,576 faces |
| --- | ---: | ---: |
| XT save | 117.338 (115.221–121.695) | 959.976 (952.177–987.243) |
| XT load | 105.158 (104.365–107.258) | 895.031 (887.329–919.373) |
| XT round trip | 223.327 (220.613–231.454) | 1864.457 (1848.552–1926.335) |
| STEP save | 92.883 (92.215–96.566) | 804.074 (795.260–817.442) |
| STEP load | 133.376 (130.686–137.156) | 969.176 (959.935–988.128) |
| STEP round trip | 227.313 (225.792–234.615) | 1785.946 (1776.118–1789.743) |
| Body checker | 67.106 (66.282–69.612) | 696.118 (683.552–743.251) |

At grid 64 the XT file was 19,797,630 bytes and the STEP file 24,916,458.
Load rates were 21.095 and 24.518 MiB/s respectively. Use
`XT_GRID=64 STEP_GRID=64 cargo bench --locked -p openkernel-bench --bench xt_large --bench step_large`
and `cargo bench --locked -p openkernel-bench --bench check_large`.

The smaller 1,536-face checker case measured 12.064 ms (10.439–33.907).
From grid 32 to 64, four times as many faces cost about 10.4 times as
much to check. The two shell membership scans in check.rs are quadratic
in the number of faces in a shell. The checker-only run includes other
checks, so isolating those scans will require a separate paired run.

## Production tessellation after XT import · 2026-12-14

Run `cargo bench --locked -p openkernel-bench --bench exchange_mesh`.
Revision fe4e0af, tessellator 46229e0. Same arm64 host and Rust version
as above, one-minute load 11.80. Each model was restored from XT and
compared to the input before timing. Chord 0.005 model units, angle
0.15 radians. One warm-up, seven measured calls to the public tessellator.

| Model | Triangles | Median ms | Range ms | Triangles/s | Max sampled gap |
| --- | ---: | ---: | ---: | ---: | ---: |
| Unit cube, grid 32 | 12,288 | 16.347 | 14.517–16.831 | 751,690 | 0 |
| Lens of two radius-2 spheres | 5,724 | 1.918 | 1.769–2.098 | 2,984,813 | 0.0041928 |
| Torus, radii 3 and 1 | 14,204 | 6.679 | 6.381–6.969 | 2,126,798 | 0.0028529 |

All outputs passed checks for paired directed edges, one fan per vertex,
Euler characteristic, signed volume (within 2%) and area (within 1%).
Gaps are distances to the analytic surface at triangle centroids and
edge midpoints. This samples the surface error without bounding it
everywhere. Validation runs outside the timer. The cube has many small
faces, so the rate per triangle includes considerably more face setup.

## Effect of counting face uses once · 2026-12-14

91bd6a0 and 1783a98 differ only in the checker. Same release settings,
workloads and host as above. Five consecutive old/new pairs of
`check_large`, seven measured samples each. Median of run medians with
their range in ms. Other workloads could run on this machine.

| Faces | Previous | Count once | Speedup |
| ---: | ---: | ---: | ---: |
| 1,536 | 10.193 (10.134–12.245) | 8.244 (8.193–8.531) | 1.24× |
| 6,144 | 66.812 (66.680–72.202) | 33.893 (33.383–34.539) | 1.97× |
| 24,576 | 697.197 (689.091–711.435) | 142.923 (140.923–154.333) | 4.88× |

One additional old/new pair of `XT_GRID=64` runs with seven timed
samples each. Both produced 19,797,630 bytes and all checks passed.

| XT operation | Previous ms | Count once ms | New rate |
| --- | ---: | ---: | ---: |
| Save | 977.392 (962.734–1011.168) | 422.902 (412.482–536.686) | 44.645 MiB/s |
| Load | 911.809 (898.922–980.141) | 354.729 (350.103–403.394) | 53.225 MiB/s |
| Round trip | 1897.247 (1872.809–1926.627) | 777.943 (761.727–856.354) | 1.285 models/s |

These results apply to unusually large shells of planar quads. The
lookup now uses ordered maps, so near-proportional elapsed times on
these samples do not establish a linear complexity bound.

## Shared XT definitions · 2026-12-14

04533e5 on the same arm64 host, one-minute load 8.38. Run
`XT_INSTANCES=100000 cargo bench --locked -p openkernel-bench --bench xt_large`.
One radius-0.25 sphere definition and 100,000 translated instances
including one identity placement produced 14,627,958 bytes. Each
instance has a separate transform. One warm-up and seven samples with
byte checks after every save and comparisons of every instance and the
shared definition after every load. The model stays in memory.

| Operation | Median ms | Range ms | Instances/s |
| --- | ---: | ---: | ---: |
| Save | 60.604 | 58.469–64.265 | 1,650,048 |
| Load | 86.633 | 83.986–91.064 | 1,154,293 |

This measures occurrence and transformation records. It does not
materialise, transform or tessellate 100,000 separate bodies.

## Production intersection queries · 2026-12-14

Clean archive of 90931c1, same arm64 host, one-minute load 11.40.
`cargo bench --locked -p openkernel-bench --bench intersect` in release
mode. One warm-up and seven batches on one thread, including allocation
of all results. Input generation, verification and destruction are
outside the timer. Linear tolerance 1e-8.

| Query | Pairs/batch | Median ms | Range ms | Pairs/s |
| --- | ---: | ---: | ---: | ---: |
| Line and unit sphere | 131,072 | 1.751 | 1.720–1.775 | 74,848,373 |
| Perpendicular cylinders | 32 | 2.208 | 2.185–2.355 | 14,494 |

Lines use 4,096 distinct offsets repeated 32 times. Counts and radial
residuals are checked, including tangencies and misses. The cylinders
have radii 1 and 0.310–0.434, with the larger cylinder first. The
solver must find two closed branches of opposite X sign. Every chart
point and 64 further samples per branch are checked against both
equations. The cases exclude known unresolved narrow-loop and reversed
operand failures at this revision. These rates exclude imprinting,
classification and topology construction. They cannot predict boolean
throughput or speed relative to another kernel.

## Production boolean operations and XT exchange · 2026-12-14

Revision 16bb6d4 includes the core solver from 320e05c. Run
`cargo bench --locked -p openkernel-bench --bench boolean_exchange`.
Apple silicon arm64, Rust 1.95.0, one thread, preceding one-minute load
8.31. Each of seven timed batches follows the same path as one untimed
warm-up. The public XT decoder loads a part array of 512 bodies. The
solver processes 256 independent pairs, cycling through 86 intersections,
85 unions and 85 subtractions. The encoder saves all 256 results together.
Each phase is timed separately, excluding file I/O and final destruction.
After timing, the harness reopens every result, compares input and output
bodies by ID against their in-memory originals and checks area and volume
against analytic formulas within 1e-7 absolute error.

| Shape and phase | Median ms | Range ms | Rate per second |
|---|---:|---:|---:|
| Blocks, load 2,546,794 bytes | 30.015 | 29.523–31.712 | 8,529 pairs |
| Blocks, boolean | 16.469 | 16.251–16.957 | 15,544 operations |
| Blocks, save 2,068,516 bytes | 22.811 | 22.702–22.995 | 11,223 bodies |
| Spheres, load 210,405 bytes | 2.214 | 2.188–2.319 | 115,643 pairs |
| Spheres, boolean | 7.399 | 7.163–7.535 | 34,599 operations |
| Spheres, save 208,522 bytes | 3.452 | 3.435–3.466 | 74,163 bodies |

The side-two cubes overlap at a corner with three distinct displacements.
The unit spheres overlap along Z with centre separation from 0.5 to just
under 1.5. These results cover regular overlaps only. Thin slivers,
tangencies, complex parts and spline surfaces require separate measurements.
No equivalent public Parasolid or OCCT workload has been established.

### XT flat assembly control after nested graph support

Same host and Rust version as the production boolean run. Compared
16bb6d4 with the same build plus the assembly source in ec81f17.
`XT_INSTANCES=100000 cargo bench --locked -p openkernel-bench --bench xt_large`
wrote 14,627,958 bytes in both cases, with byte stability within each
run and every placement checked after decoding. Seven single-thread
samples followed one warm-up.

| Version | Load median and range, ms | Save median and range, ms |
|---|---:|---:|
| Flat only | 86.512 (82.279–90.383) | 59.829 (58.312–64.535) |
| Flat via shared graph | 81.856 (81.333–86.640) | 56.091 (55.656–59.065) |

The ranges overlap. These sequential samples show no clear regression
in the flat API. They do not measure deep graph traversal.

## Core booleans and tessellation · 2026-12-14 (Fable)

Working tree at dc5926a plus the two benchmark targets, the same arm64
host as above, other work running alongside. Release mode, one thread.
`cargo bench --locked -p openkernel-bench --bench boolean` and
`--bench tessellate`. Operands are built outside the timer, and every
result's volume is checked against its closed form outside the timer.
Nine samples per boolean task, seven per tessellation task. These are
first measurements of unoptimised code: no spatial index beyond a sweep
of face boxes along x, and nothing runs in parallel.

| Boolean | Input faces | Median ms | Range ms |
| --- | ---: | ---: | ---: |
| Unite two blocks at a corner | 12 | 0.531 | 0.357–2.065 |
| The same, result not checked | 12 | 0.229 | 0.195–0.346 |
| Subtract a cylinder from a plate | 9 | 1.084 | 0.318–2.428 |
| Intersect two spheres | 2 | 0.098 | 0.081–0.147 |
| Intersect crossed cylinders (contoured) | 6 | 1.359 | 1.152–2.382 |
| Bar through a tiled cube, unchecked | 1,542 | 5.640 | 5.567–6.121 |
| Bar through a tiled cube, unchecked | 6,150 | 21.717 | 21.298–22.020 |
| Bar through a tiled cube, unchecked | 24,582 | 100.769 | 98.786–106.838 |
| 16 holes drilled in turn, unchecked | grows | 12.158 | 12.051–12.348 |
| 64 holes drilled in turn, unchecked | grows | 169.158 | 165.165–171.878 |

"Checked" runs include the full body checker on the result, which is on
by default. The tiled cube is the corpus fixture with N = 16, 32 and 64,
cut by a square bar a quarter as wide placed off the grid lines. Time
grows in step with the face count: about 4 µs per input face. Drilling
holes in turn costs more per hole as the plate gathers faces: 0.76 ms a
hole for 16, 2.6 ms a hole for 64, because every face of the body is
prepared afresh for each operation.

| Tessellation | Chord | Triangles | Median ms | Triangles/s |
| --- | ---: | ---: | ---: | ---: |
| Unit sphere | 1e-2 | 2,208 | 2.669 | 827,000 |
| Unit sphere | 1e-3 | 22,052 | 8.230 | 2,679,000 |
| Unit sphere | 1e-4 | 222,312 | 120.841 | 1,840,000 |
| Torus 2, 0.5 | 1e-2 | 3,944 | 2.367 | 1,667,000 |
| Torus 2, 0.5 | 1e-3 | 38,796 | 22.297 | 1,740,000 |
| Torus 2, 0.5 | 1e-4 | 384,282 | 302.811 | 1,269,000 |
| Tiled cube, 1,536 faces | 1e-3 | 3,072 | 3.794 | 810,000 |
| Tiled cube, 24,576 faces | 1e-3 | 49,152 | 56.734 | 866,000 |
| Plate with 36 holes | 1e-2 | 2,892 | 1.402 | 2,063,000 |
| Plate with 36 holes | 1e-3 | 5,772 | 3.304 | 1,747,000 |

The angle limit is 20 degrees throughout. Every mesh is checked to be
closed. The plate is a boolean result: a 6 by 6 by 1 block with 36
cylinders subtracted.

No figure here is compared with another kernel. I have found no
publicly published Parasolid timing for operations like these, and
published OpenCASCADE figures are for different models on different
machines, so a side-by-side table would not be a fair one. The numbers
are a baseline for our own later work.

## Checked production boolean exchange · 2026-12-14

Revision 4496873. Same host, compiler, command, batch sizes, input and
output byte counts, checks and timing method as 16bb6d4 above. One-minute
load 7.95. Use these rates for the current default API, which now checks
every result before returning it. Revision dc5926a also changed sliver
handling and spline checks, so the timing difference alone does not
isolate checker cost.

| Shape and phase | Median ms | Range ms | Rate per second |
|---|---:|---:|---:|
| Blocks, load | 30.373 | 29.888–31.761 | 8,428 pairs |
| Blocks, boolean | 27.098 | 27.000–27.924 | 9,447 operations |
| Blocks, save | 22.611 | 22.486–23.185 | 11,322 bodies |
| Spheres, load | 2.226 | 2.210–2.349 | 114,987 pairs |
| Spheres, boolean | 9.261 | 9.202–9.315 | 27,642 operations |
| Spheres, save | 3.366 | 3.348–3.414 | 76,057 bodies |

## Rational spline panel · 2026-12-14

Revision 7676a84. Apple silicon arm64, Rust 1.95.0, one thread,
one-minute load 5.25 at start. Run
`XT_SPANS=32 cargo bench --locked -p openkernel-bench --bench xt_large`.
Add `XT_CONSTRUCTION=1` to keep the same spline as separate construction
geometry on the block. The top face then retains its original plane.
All six cases use clamped cubic U and quadratic V splines with N spans
per direction. Control weights are positive and vary in the interior.
A warm-up round trip precedes seven interleaved runs. Every save must
repeat byte for byte. Every load checks body equivalence, degrees,
knots, weights and all control positions. Measurements are median
milliseconds with observed ranges. Both XT paths include validation.

| Use | Poles | XT bytes | Body check | XT save | XT load |
|---|---:|---:|---:|---:|---:|
| Top face | 11 × 10 | 10,363 | 50.690 (49.732–51.317) | 50.397 (49.646–51.895) | 51.273 (50.696–52.224) |
| Top face | 19 × 18 | 28,237 | 200.860 (195.461–210.773) | 200.082 (197.077–204.617) | 210.580 (205.641–244.133) |
| Top face | 35 × 34 | 96,826 | 798.660 (790.212–813.049) | 808.064 (794.496–899.236) | 843.776 (831.002–1431.060) |
| Construction | 35 × 34 | 96,826 | 0.017 (0.017–0.020) | 0.335 (0.330–0.352) | 0.231 (0.226–0.259) |
| Construction | 259 × 258 | 5,660,650 | 0.024 (0.020–0.036) | 16.726 (16.337–19.787) | 11.367 (10.958–12.164) |
| Construction | 515 × 514 | 22,539,784 | 0.030 (0.026–0.032) | 64.389 (63.157–65.573) | 41.366 (40.803–41.715) |

With 32 spans the two files have the same byte count. The standalone
checker on the attached panel costs about as much as the full save.
Doubling the number of spans in both directions roughly quadruples
check time here. The core's nearest-point search samples the product
of both span sets for every query. Profile this path before tuning
numeric formatting. The 22.54 MB construction case measures array
handling without boundary-to-surface queries. It cannot predict the
cost of an equivalently dense trimmed face.

### Cylinder intersection scale and order · 43c1c37

2026-12-14, same local host, release mode, load averages 13.99, 10.75,
8.63 before building. Run `cargo bench --locked -p openkernel-bench --bench intersect`.
One warmup followed by seven batches on one thread. Result allocation
is timed. Checks and release of the batch occur after the timer stops.

| Pair | Batch | Median ms | Range ms | Pairs/s |
|---|---:|---:|---:|---:|
| Line and sphere | 131072 | 2.008 | 1.825–2.675 | 65,283,028 |
| Unit cylinder first, radius 0.310–0.434 second | 32 | 4.560 | 4.181–5.140 | 7,017 |
| Same, reversed | 32 | 4.965 | 4.808–5.233 | 6,446 |
| Unit cylinder first, radius 0.001–0.00875 second | 32 | 3.915 | 3.826–4.144 | 8,174 |
| Same, reversed | 32 | 4.961 | 4.957–5.063 | 6,451 |

Axes are perpendicular and offset by 0.2. The axial window on the first
support is [−2, 2]. Each cylinder pair must return two closed branches
on opposite sides. Check the radial residual on both surfaces at all
chart points and 64 additional parameters to 1e-8. The earlier solver
missed small branches in one order, so no speed ratio is reported there.
These rates cover surface intersections alone.

### Matched tolerant cuts · f149687

2026-12-14, same machine. Run `cargo bench --locked -j 2 -p openkernel-bench --bench boolean_exchange`
in a clean checkout. The job limit applies to compilation. Timed code
runs on a single thread with one warmup and seven repetitions. Results
below are local elapsed times under **heavy concurrent load**. Load
averages went from 36.93, 31.53, 23.21 before compiling to 35.17, 32.61,
25.17 at completion. Use these to guide profiling. Timing variance makes
this run unsuitable for regression thresholds or cross-kernel comparisons.

Each table cell gives the median in milliseconds for 256 cases followed
by the minimum and maximum. The output checker runs independently. Both
XT save and the production solver already perform validation. Do not
add the checker column to the pipeline time.

| Case | XT load | Boolean | Output checker | XT save | Operations/s |
|---|---:|---:|---:|---:|---:|
| Overlapping blocks | 64.2 (53.1–95.7) | 57.9 (50.1–92.7) | 14.0 (11.4–19.4) | 49.6 (39.2–71.7) | 4,424 |
| Overlapping spheres | 9.3 (5.7–185.2) | 58.4 (26.8–225.8) | 10.2 (5.2–73.0) | 19.7 (9.8–168.4) | 4,386 |
| Accurate cuts | 173.2 (102.4–211.2) | 162.8 (126.5–237.4) | 47.3 (14.5–70.2) | 125.0 (97.6–150.8) | 1,573 |
| Tolerant cuts | 195.2 (92.9–1550.5) | 1244.7 (767.9–4539.5) | 708.1 (435.9–3390.5) | 1216.6 (488.2–6061.5) | 206 |

The matched cases cut the same 2 × 3 × 4 block with a 4 × 3 × 6 tool.
Only the source representation of one edge changes. The tolerant case
uses two parameter curves with different speeds at tolerance 1e-5.
The cut varies from y = 0.25 to just below 2.75. Cycle through intersection,
union and subtraction. For every pass, decode the results, compare them
with the solver output, verify closed-form volume and area to 1e-7 and
require one surviving tolerant edge on each tolerant result.
Accurate input/output arrays were 2,397,567 / 1,539,148 bytes and
tolerant arrays were 2,564,113 / 1,952,532 bytes.

### Projection reuse and tolerant cuts, 2026-12-14

Reran clean snapshots on the same host. First 7de2006, then b38ccb1
as a control for varying load. Both use the same 256 pairs, encoded
sizes, warmup and seven samples described above. Commands were
`cargo bench --locked -j 2 -p openkernel-bench --bench boolean_exchange`
and `XT_SPANS=32 cargo bench --locked -j 2 -p openkernel-bench --bench xt_large`.
All outputs passed validation. Times are medians in ms with min–max.

| Revision and cut | XT load | Boolean | Output checker | XT save | Operations/s |
|---|---:|---:|---:|---:|---:|
| b38ccb1 accurate | 52.7 (51.6–53.0) | 48.3 (47.4–48.8) | 8.5 (8.2–8.7) | 28.0 (27.4–30.4) | 5,297 |
| 7de2006 accurate | 53.3 (51.4–54.6) | 48.9 (48.5–49.1) | 8.5 (8.3–8.7) | 28.1 (27.8–28.7) | 5,238 |
| b38ccb1 tolerant | 91.6 (90.0–378.4) | 709.4 (706.8–1986.3) | 455.3 (440.3–1533.4) | 503.4 (490.9–1999.6) | 361 |
| 7de2006 tolerant | 71.2 (70.1–91.7) | 142.4 (140.9–167.8) | 45.6 (45.2–63.9) | 80.1 (79.5–214.5) | 1,797 |

Tolerant solve throughput increased by 4.98× across the projection and
knot handling changes. Standalone checking took about one tenth as long.
The accurate control changed by less than 2%. Even with reuse a tolerant
cut costs about 2.9× as long as its accurate counterpart on this input.

Same 35 × 34 rational net on a solid, 96,826 bytes. Each load creates a
fresh surface. The checker and writer reuse the original warmed surface.

| Revision | Check | Save | Load |
|---|---:|---:|---:|
| b38ccb1 | 1456.85 (1269.97–4134.03) | 1284.53 (1267.07–5123.71) | 1272.51 (1262.92–4621.63) |
| 7de2006 | 0.312 (0.283–1.149) | 1.258 (1.043–1.673) | 74.404 (38.136–109.097) |

The one-minute load average changed from 13.34 to 11.55 on 7de2006
and from 9.93 to 15.07 on b38ccb1. The wide ranges, especially on the
older revision, limit the precision of the comparison. Treat these as
local observations. No external performance baseline is implied.

### Cost of the first surface check, 2026-12-14

Snapshot 7794bc8 plus the first-check timer. Run the previous `xt_large`
command with `XT_SPANS` set to 8, 16, 32 and 64 respectively. The new
column checks a separately constructed body once per repetition.
Construction is untimed. The other check and save use a warmed body.
Seven samples per column, in milliseconds. One-minute load average
18.57 at compile start and 14.62 at completion.

| Spans | Bytes | First check | Repeat check | XT save | XT load |
|---|---:|---:|---:|---:|---:|
| 8 | 10,363 | 1.888 (1.405–3.190) | 0.119 (0.092–0.282) | 0.266 (0.216–0.681) | 1.578 (1.493–2.934) |
| 16 | 28,237 | 5.544 (5.400–5.678) | 0.145 (0.123–0.149) | 0.382 (0.354–0.434) | 5.702 (5.665–5.890) |
| 32 | 96,826 | 21.899 (21.725–22.097) | 0.216 (0.211–0.291) | 0.749 (0.729–0.787) | 22.546 (22.083–23.145) |
| 64 | 365,613 | 88.724 (88.133–90.587) | 0.503 (0.478–0.540) | 2.215 (2.157–2.408) | 89.881 (89.438–90.742) |

At 32 and 64 spans the medians for first check and full load are
within 3% of each other. Doubling the spans in both directions roughly
quadruples each time. Reducing the initial projection cost is the
most promising next experiment for this family of models.

## Core booleans after milestone 3 · 2026-12-14 (Fable)

Commit 8cd832d, the same arm64 host, release mode, one thread,
`cargo bench --locked -p openkernel-bench --bench boolean`. The machine
was under heavy load from other work throughout (load average above 30),
so each row gives the same binary's figure for commit 92138b3, run
minutes apart under the same load, as its control. Compare within a row
and not with the quieter run in the first table.

| Boolean | Input faces | 92138b3 ms | 8cd832d ms |
| --- | ---: | ---: | ---: |
| Unite two blocks at a corner | 12 | 0.193 | 0.236 |
| The same, result not checked | 12 | 0.112 | 0.149 |
| Subtract a cylinder from a plate | 9 | 0.490 | 0.284 |
| Intersect two spheres | 2 | 0.179 | 0.070 |
| Intersect crossed cylinders (marched) | 6 | 1.745 | 1.306 |
| Bar through a tiled cube, unchecked | 1,542 | 9.416 | 10.348 |
| Bar through a tiled cube, unchecked | 6,150 | 34.613 | 37.213 |
| Bar through a tiled cube, unchecked | 24,582 | 157.562 | 150.586 |
| 16 holes drilled in turn, unchecked | grows | 20.261 | 13.865 |
| 64 holes drilled in turn, unchecked | grows | 280.036 | 212.974 |

Between the two commits the boolean learned to keep tolerant edges, which
adds a pass that gives every edge its geometry after the body is sewn.
Differences of a fifth either way are within what the load does to
repeated runs. Two steps that grew with the square of the size were
removed on the way: vertices are merged by cell and no longer by a sweep
along x, and the tolerance of each vertex is gathered in one pass.

A cut through a tolerant edge (a 2 by 2 by 2 block with one edge held as
two SP-curves 2e-6 apart, a half-unit notch taken out of the middle of
it, measured in a scratch test, 200 repetitions):

| Step | Before 8026414 | After |
| --- | ---: | ---: |
| Subtract, result not checked | 11.2 ms | 0.65 ms |
| Checker on the result | 1.2 ms | 0.34 ms |

The gain is from four changes in `crates/geom`: B-spline evaluation that
allocates nothing, a point evaluated without its derivatives, sample
points kept with each curve and surface for nearest-point searches, and
a curve that runs beside a surface no longer searched for a touch at
every sample. For scale, uniting two accurate blocks without the check
takes 0.15 ms in the table above, so a cut through a tolerant edge still
costs a few times one through accurate edges.


### Tessellation quality on XT round trips, 2026-12-14

`cargo bench --locked -p openkernel-bench --bench exchange_mesh` on an
isolated a851855 plus the new benchmark checks. One-minute load average
13.49. One warmup and seven timed meshes per row. Times exclude exchange
and all quality checks. For each triangle compare all three pairs of
corner normals on its own face, then sample the distance to that face's
surface at the centroid and the three edge midpoints. Angle limit 0.15
radians and chord limit 0.005 in model units. Sampling does not bound
the error between probes.

| Body | Triangles | Max angle | Max sampled gap | Median ms (min–max) | Triangles/s |
|---|---:|---:|---:|---:|---:|
| Tiled cube | 12,288 | 0 | 0 | 22.572 (22.288–27.378) | 544,380 |
| Lens | 5,724 | 0.12953 | 0.004193 | 2.949 (2.742–3.020) | 1,940,969 |
| Torus | 14,204 | 0.11093 | 0.002853 | 9.912 (9.791–10.501) | 1,433,071 |
| Rounded block | 3,436 | 0.14952 | 0.002882 | 1.185 (1.173–1.405) | 2,899,884 |

Two further candidate cases failed the same quality checks at this
revision and have no qualifying throughput. The rounded cup reached
0.26482 radians and a 0.005142 gap. The rational loft reached 0.21205
radians and a 0.003738 gap. Both were closed with positive volume.

## Plane cuts through analytic and spline walls

Run `cargo bench --locked -j 2 -p openkernel-bench --bench sections`.
At 960b4be each source first passed an XT round trip. The same 20³ tool
cut each solid at z = 2. Each sample includes intersection, difference
and union. The checker and exchange timings cover those three results.
After timing, we compared XT topology and verified each volume against a
section integral to 1e-7 before and after each exchange. One thread, one
warm-up, seven samples. Times in ms are medians (min–max). The host was
busy, with one-minute load averages of 34.42 before building and 23.90
at completion.

| Wall | Three booleans | Results/s | Standalone check |
|---|---:|---:|---:|
| Cylinder, r = 2, h = 4 | 0.926 (0.888–1.099) | 3,239 | 0.088 (0.086–0.097) |
| Same cylinder, rational | 373.805 (352.840–1036.337) | 8.03 | 16.275 (14.741–21.358) |
| Moving ellipse loft | 108.786 (107.926–180.378) | 27.58 | 21.173 (21.084–42.822) |

| Wall | Format | Bytes | Save | Load |
|---|---|---:|---:|---:|
| Cylinder | XT | 6,362 | 0.251 (0.240–0.307) | 0.276 (0.240–0.364) |
| Rational cylinder | XT | 20,835 | 17.965 (16.415–23.232) | 19.504 (17.616–35.255) |
| Moving ellipse | XT | 22,663 | 23.170 (22.985–37.670) | 25.049 (24.919–39.848) |
| Cylinder | STEP | 11,264 | 0.231 (0.226–0.251) | 0.344 (0.329–0.389) |
| Rational cylinder | STEP | 18,299 | 17.183 (15.676–22.088) | 1.390 (1.319–2.374) |
| Moving ellipse | STEP | 18,399 | 21.977 (21.876–34.228) | 1.560 (1.540–2.735) |

The rational representation cost about 404 times as much to solve for
this particular cylinder cut. The large spread warrants a matched rerun
after changes. STEP stores a reduced exact spline for the section where
XT retains the intersection charts, so decoding entails different work.

## Constant-radius blends · 2026-12-14

Run `cargo bench --locked -j 2 -p openkernel-bench --bench blends`.
Isolated checkout of f24a3c0. One thread, one warm-up and seven samples,
median (min–max) in ms. One-minute load averages were 56.74 before
building and 59.00 at the end. Treat the figures as a busy-host baseline.

| Unit radius selection | Faces | Blend | Edges/s | XT save + load |
|---|---:|---:|---:|---:|
| One upright | 7 | 0.400 (0.361–0.660) | 2,497 | 0.188 (0.163–0.245) |
| Four uprights | 10 | 1.609 (1.561–2.615) | 2,486 | 0.276 (0.264–0.880) |
| All twelve edges | 26 | 13.027 (12.875–19.249) | 921 | 0.692 (0.687–0.750) |
| Cylinder top rim | 4 | 0.126 (0.123–0.152) | 7,944 | 0.059 (0.057–0.065) |

A blend sample rounds the selected edges of a fresh 6×8×10 block or a
radius-three cylinder of height four. Input construction is excluded.
The all-edge case also creates eight spherical corners. The XT column
covers serializing and restoring one result. Each sample must pass the
checker, expected face count, XT comparison, analytic volume and area
checks outside the timers.

## One counterbore in a perforated plate · 2026-12-14

Run `cargo bench --locked -j 2 -p openkernel-bench --bench plate`.
Revision d4a632e, one-minute load 11.72 before building and 10.30 at
completion. One warm-up and seven samples, median (min–max) in ms.

Each plate has thickness 2 and an odd square grid of radius 0.5
through-holes on pitch 2. The tool enlarges only the central hole to
radius 0.75 for a depth of 0.5. Plate construction is untimed. XT
and mesh timings apply to the result of the cut. Validation checks
face count, topology, XT equality, surface area, volume, mesh closure,
Euler characteristic and signed volume. Mesh settings are 0.002 chord
and 0.12 radians. These mesh rates are for closed meshes. This harness
does not measure deviation from the support of each triangle.

| Holes | Counterbore | XT bytes | Save | Load | Triangles | Mesh |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.748 (0.446–1.884) | 4,736 | 0.280 (0.163–0.406) | 0.223 (0.140–0.310) | 440 | 0.709 (0.656–1.057) |
| 9 | 0.730 (0.624–0.925) | 9,347 | 0.235 (0.203–0.292) | 0.213 (0.186–0.271) | 2,168 | 1.626 (1.458–2.057) |
| 25 | 1.479 (1.435–1.596) | 18,583 | 0.468 (0.458–0.488) | 0.433 (0.423–0.493) | 5,624 | 3.923 (3.865–3.985) |
| 81 | 5.499 (5.382–5.610) | 51,919 | 1.672 (1.618–1.778) | 1.595 (1.545–1.658) | 17,720 | 12.302 (12.062–12.504) |

The first case has substantial timing noise. From 9 to 81 holes,
counterbore throughput fell from 1,370 to 182 cuts/s. Both the plate
extent and number of existing loops increase across this series.

## XT node storage · 2026-12-14

I compared d4a632e with the node storage change in b7fcb00 using two
release builds of `cargo bench --locked -p openkernel-bench --bench xt_large`.
The candidate preceded a cleanup in the multipart writer that this
single-body benchmark does not call. Each run checks stable bytes on
save and compares the entire imported model. Each task gets a warm-up
and seven samples. Values below are the median of run medians in ms,
with their range in parentheses.

With `XT_GRID=32`, three pairs alternated which version ran first.
The file was 4,516,332 bytes. One-minute load went from 8.98 to 8.12.
With `XT_GRID=64`, two pairs ran in opposite orders. The file was
19,797,630 bytes. One-minute load went from 7.63 to 7.32.

| Faces | Operation | Ordered map | Direct slots with sparse fallback | Time saved |
|---:|---|---:|---:|---:|
| 6,144 | Save | 89.976 (87.139–90.201) | 71.288 (70.186–72.690) | 20.8% |
| 6,144 | Load | 83.618 (80.776–86.676) | 56.281 (54.890–58.316) | 32.7% |
| 6,144 | Round trip | 171.378 (167.080–177.990) | 127.223 (123.433–128.806) | 25.8% |
| 24,576 | Save | 424.764 (422.556–426.972) | 347.067 (345.390–348.744) | 18.3% |
| 24,576 | Load | 388.919 (386.613–391.225) | 266.777 (266.059–267.494) | 31.4% |
| 24,576 | Round trip | 806.454 (805.148–807.760) | 612.965 (609.817–616.112) | 24.0% |

These fixtures have sequential file indices. Sparse or out-of-order
nodes still use an ordered map beyond the consecutive prefix.

### Text scanning and numeric emission

Two more paired runs in opposite orders on the same machine compared
the direct-slot build above with the text changes in d2c2882.
The 6,144-face grid and 100,000-instance sphere assembly each used
one warm-up and seven timed samples per task in each run. One-minute
load was 8.92 at the start and 8.86 at the end. Each cell gives the
two run medians in ms, in chronological order for that version.

| Input | Operation | Before | After |
|---|---|---:|---:|
| Grid | Save | 70.500, 70.670 | 67.675, 71.120 |
| Grid | Load | 55.123, 55.171 | 53.495, 55.366 |
| Grid | Round trip | 124.144, 125.055 | 123.102, 123.487 |
| Instances | Save | 63.504, 63.028 | 42.048, 40.205 |
| Instances | Load | 76.276, 76.330 | 70.999, 68.691 |

The assembly contains many axis-aligned transforms with zero and unit
components. The common-field path saved 35% on average for assembly
writes. The grid results overlap on individual save and load timings.
The byte counts remained 4,516,332 and 14,627,958 respectively.

## Sweeps and meshes of restored solids

Local aarch64-apple-darwin, rustc 1.95.0, release, one warm-up and
seven timed calls per row. The two builds ran concurrently. The one-minute
load was 11.50–14.87 at the start and end of the sweep run and 13.06–14.24
for the mesh run. These samples describe this machine under load.

Run `cargo bench --locked -p openkernel-bench --bench sweeps` (4357574).
Profile preparation and XT verification are untimed. The prism has a
regular polygonal section and sweep vector (3, −4, 12). The shaft has
a straight bore and alternates between two cone tapers. Each result
must match independent volume, area and centre calculations.

| Shape | Faces | Build median ms (range) | Mass median ms (range) |
|---|---:|---:|---:|
| Oblique prism | 34 | 0.012 (0.010–0.021) | 0.294 (0.287–0.296) |
| Corrugated shaft | 35 | 0.015 (0.014–0.042) | 8.417 (8.009–8.595) |
| Oblique prism | 258 | 0.067 (0.064–0.091) | 2.317 (2.301–2.384) |
| Corrugated shaft | 259 | 0.074 (0.071–0.081) | 65.172 (64.152–70.861) |

Run `cargo bench --locked -p openkernel-bench --bench exchange_mesh`
(c36a91c). Each mesh must be closed with the expected Euler characteristic,
area within 1% and volume within 2%. Measure normal angles across all
triangle sides and distances at edge midpoints and triangle centroids.
The limits are 0.15 radians and 0.005 length units. These samples cannot
establish a continuous distance bound. XT I/O and checks are untimed.

| Shape | Triangles | Median ms (range) | Peak angle | Peak sampled gap |
|---|---:|---:|---:|---:|
| Tiled cube | 12,288 | 14.849 (14.671–15.041) | 0 | 0 |
| Lens | 5,724 | 2.428 (2.372–2.597) | 0.1295268 | 0.0041928 |
| Ring torus | 14,204 | 6.704 (6.493–7.541) | 0.1109300 | 0.0028529 |
| Rolled block | 3,436 | 1.622 (1.337–1.851) | 0.1495199 | 0.0028824 |
| Rounded cup | 7,230 | 3.151 (2.997–3.288) | 0.1432510 | 0.0049723 |
| Rational loft | 4,140 | 4.108 (3.929–4.287) | 0.1499578 | 0.0028696 |

## STEP coordinate and reference output

Compared c1bbfc5 with 4ab83db on the same aarch64-apple-darwin host,
rustc 1.95.0, release. Use `STEP_GRID=32 cargo bench --locked -p openkernel-bench --bench step_large`
and repeat with 64. Each run uses one warm-up and seven samples per
operation. The smaller grid ran before/after then after/before and the
larger ran after/before. One-minute load was 12.71 at the start and
10.04 at the end. Values are run medians in ms.

| Faces | Bytes | Task | Before | After |
|---|---:|---|---:|---:|
| 6,144 | 5,993,894 | Save | 61.035, 60.198 | 46.482, 46.308 |
| 6,144 | 5,993,894 | Round trip | 160.062, 159.012 | 149.474, 146.393 |
| 24,576 | 24,916,460 | Save | 250.016 | 191.130 |
| 24,576 | 24,916,460 | Round trip | 664.949 | 610.774 |

Direct coordinate writes and single-buffer reference lists cut the
large-grid save time by 23.6%. The larger model loaded in 411.460 ms
before and 412.990 ms after. Both builds checked deterministic output,
the imported entity counts and unit volume at each size.

### STEP record parsing and lookup

Same release setup and grids. Each number below is a median of seven
samples after warm-up. Each 32-grid pair ran twice in opposite orders,
and each 64-grid pair once. The first change (9cec7fd) parses IDs as
digits and allocates one record for a simple instance. The second
(cf37bae) shares an index across all shapes and avoids dynamic spline
type names during import. Timings include building the index and
reading the body through the public API.

| Change | Faces | Load before (ms) | Load after (ms) | Round trip before (ms) | Round trip after (ms) |
|---|---:|---:|---:|---:|---:|
| Parse | 6,144 | 98.479, 99.959 | 85.729, 86.776 | 146.872, 146.056 | 132.344, 133.225 |
| Parse | 24,576 | 411.282 | 359.811 | 607.171 | 557.804 |
| Lookup | 6,144 | 87.334, 87.197 | 79.190, 78.816 | 134.934, 133.710 | 125.800, 125.034 |
| Lookup | 24,576 | 361.403 | 331.729 | 558.038 | 524.830 |

An earlier small-grid parse run was noisy. Load medians rose from
111.819 and 99.246 to 121.234 and 137.136 ms, while even the unchanged
writer had individual samples exceeding 340 ms. The table shows the
repeat where all four save medians stayed within 45.692–46.399 ms.
The public document retains its sorted map. The index adds one pointer
per entity, with high labels resolved through that map.

## Offset, hollow and booleans after milestone 4 · 2026-12-14 (Fable)

Commit fc23f73, Apple M4 Max, rustc 1.95.0, release mode, one thread, the
machine under moderate load from other work (load average about 12).
`cargo bench --locked -p openkernel-bench --bench offset` and
`--bench boolean`. Operands are built outside the timer, one warm-up, nine
samples, and every result's volume is checked against its closed form.

| Task | Input faces | Median ms |
| --- | ---: | ---: |
| Offset a block | 6 | 0.028 |
| Offset a block with every edge rounded | 26 | 0.179 |
| Offset a plate with 36 holes | 42 | 0.545 |
| Hollow a block, closed | 6 | 0.181 |
| Hollow a block, one face open | 6 | 0.196 |
| Hollow a block with every edge rounded, closed | 26 | 9.243 |

An offset includes the checker over its result. Hollowing is an offset
and a subtraction. The rounded block is slow because its two skins are
0.5 apart everywhere and every cylinder of one is tested against the
crossing cylinders of the other, whose radii differ by the wall: those
pairs are marched, and none of them meets inside its faces.

| Boolean | Input faces | Median ms |
| --- | ---: | ---: |
| Unite two blocks at a corner | 12 | 0.150 |
| The same, result not checked | 12 | 0.091 |
| Subtract a cylinder from a plate | 9 | 0.181 |
| Intersect two spheres | 2 | 0.047 |
| Intersect crossed cylinders (marched) | 6 | 0.760 |
| Bar through a tiled cube, unchecked | 1,542 | 7.173 |
| Bar through a tiled cube, unchecked | 6,150 | 26.038 |
| Bar through a tiled cube, unchecked | 24,582 | 105.838 |
| 16 holes drilled in turn, unchecked | grows | 9.380 |
| 64 holes drilled in turn, unchecked | grows | 140.394 |

These are lower than the table after milestone 3 mostly because the
machine was less loaded, not because of a change: joining faces that
carry on from each other added a pass over the kept faces, and the
figures show that it costs nothing that can be measured here.

Tessellation was measured before and after the change that holds every
side to the chord and the angle (0255c07 against dfcbf61, same load,
`--bench tessellate`). Triangle counts are the same on every task, and
the medians agree to within the spread of the runs: sphere at chord
0.001, 22,052 triangles, 10.2 ms before and 11.2 ms after; torus at
0.0001, 384,282 triangles, 369.8 ms before and 306.4 ms after; tiled cube
of 49,152 triangles, 72.1 ms before and 62.1 ms after.

I did not look for published Parasolid or OCCT timings of offsetting or
hollowing in this pass, so none is set against these.

### XT exchange of offset and hollow solids

`cargo bench --locked -p openkernel-bench --bench offset_exchange`
at 1ca1e5a. Local aarch64-apple-darwin, rustc 1.95.0, release. Load
averages were 9.25 and 8.37 at the beginning and end. One warm-up
and seven samples. The second measurement encodes the result in memory
and immediately reads it back. Validation checks regions, faces, XT
equivalence, volume, area and centre outside both timers.

| Case | Faces in → out | Solve median ms (range) | XT median ms (range) |
|---|---:|---:|---:|
| Expand by 0.25 | 26 → 26 | 0.448 (0.273–0.675) | 0.944 (0.684–1.314) |
| Contract by 0.5 | 26 → 26 | 0.280 (0.190–0.371) | 0.611 (0.444–0.717) |
| Closed wall 0.5 | 26 → 52 | 9.811 (9.111–10.385) | 0.903 (0.830–1.066) |
| Closed wall 0.0001 | 26 → 52 | 21.635 (21.489–22.004) | 0.924 (0.876–1.034) |
| Open cup | 4 → 7 | 0.226 (0.192–0.289) | 0.088 (0.076–0.117) |

The first two rows had substantial timing variation. A solve-only run at
fa4e5eb measured 0.188 and 0.184 ms respectively. Its two closed walls
took 9.415 and 21.456 ms, and the cup took 0.205 ms.

## Cubic circular lofts, 2026-12-14

At 734e751, `cargo bench --locked -j 2 -p openkernel-bench --bench sweeps`
on aarch64-apple-darwin with rustc 1.95.0. Single-threaded measurement,
one warm-up and seven timed runs. One-minute host loads at command start
and finish were 11.49 and 15.28. The compiler job count is independent
of the number of benchmark threads.

| Stations | Build median ms (range) | Mass median ms (range) |
|---:|---:|---:|
| 7 | 0.376 (0.369–0.557) | 3.257 (3.239–4.614) |
| 33 | 2.548 (2.542–2.621) | 6.622 (6.608–6.677) |
| 129 | 10.831 (10.771–10.918) | 19.177 (19.093–19.337) |

Each loft interpolates circles of radius 2 + t³ at height 6t over [0,1].
All three represent the same three-face solid. Untimed checks include
volume 216π/7, centre height 273/80, surface area by independent
meridian quadrature, topology and XT round-trip equivalence. These are
local measurements. No matching public vendor timing was identified.

## Tolerant cuts through both exchange formats, 2026-12-14

At a842bc8 on aarch64-apple-darwin, rustc 1.95.0,
`cargo bench --locked -j 1 -p openkernel-bench --bench boolean_exchange`.
One warm-up and seven timed samples of 256 pairs per case, alternating
intersection, union and subtraction. The host was busy (one-minute
load average 31.01 before compilation). Timings are local observations.

| Operands | Solve median ms (range) | Operations/s |
|---|---:|---:|
| Overlapping boxes | 48.741 (47.701–50.366) | 5,252 |
| Overlapping spheres | 14.790 (14.483–15.076) | 17,309 |
| Accurate cross cuts | 55.731 (51.652–61.284) | 4,594 |
| Tolerant cross cuts | 143.376 (141.443–152.953) | 1,786 |

Each tolerant result must retain one tolerant edge through both formats.
The XT writer saved one 1,952,532-byte batch in 72.189 ms median. The
paired STEP writer produced 256 independent files totalling 2,617,511
bytes in 56.931 ms (55.652–75.108), and the paired reader loaded them in
73.972 ms (73.061–82.296). These are in-memory timings. Each decoded
result is checked against its analytic area and volume outside the timer.
The two layouts differ in batching and tolerance representation.

## Booleans after the first performance changes · 2026-12-14 (Fable)

d347f9b against 7bab24d, Apple M4 Max, rustc 1.95.0, release mode, one
thread, `cargo bench -p openkernel-bench --bench offset`, `--bench
boolean`, `--bench blends` and `--bench tessellate`. The two commits were
built in separate trees and run in the order before, after, before,
after, with the machine under other load throughout (load average 8 to 20
at the end). Both runs of each are given, so the spread can be seen.

| Task | Before ms | After ms |
| --- | ---: | ---: |
| Hollow a block with every edge rounded, closed, 26 faces | 12.915, 13.385 | 1.379, 1.326 |
| Hollow a block, one face open | 0.283, 0.283 | 0.195, 0.196 |
| Offset a plate with 36 holes, 42 faces | 0.701, 0.716 | 0.603, 0.586 |
| 16 holes drilled in turn, unchecked | 13.503, 13.476 | 5.348, 5.556 |
| 64 holes drilled in turn, unchecked | 214.123, 216.303 | 65.407, 64.389 |
| Bar through a tiled cube of 1,542 faces, unchecked | 10.312, 10.662 | 8.855, 9.108 |
| Bar through a tiled cube of 6,150 faces, unchecked | 38.325, 38.370 | 33.602, 35.184 |
| Bar through a tiled cube of 24,582 faces, unchecked | 154.059, 152.394 | 142.158, 144.961 |
| Intersect crossed cylinders (marched) | 0.897, 1.006 | 0.898, 0.892 |
| Blend, third case of `--bench blends` | 15.379, 15.506 | 12.918, 12.940 |

What changed (cf9f617 and 7bab24d):

- Curved faces are boxed by their curvature, an eighth of the square of
  each grid step times the radius that way, where they were padded by
  half the longest way across a grid cell, straight directions included.
  A pair of faces is passed over when either surface's distance keeps one
  sign over the part the two boxes share. The rounded block's two skins
  no longer have their crossing cylinders marched: 48 marched pairs
  before, none after.
- A path across a face's outline is tested only against the loops that
  reach it, and the search for a point inside a face stops stepping in
  once nothing nearer the boundary can have more room. In the 64th
  drilling this took the cutting of the two faces with 65 loops from
  6.3 ms to 0.8 ms.
- Edges are compared for lying along each other only across the two
  bodies, which was quadratic in ring edges, and points are merged
  through eight grid cells with a cheap hash instead of twenty-seven.

The intersection tests, the small booleans and every tessellation task
are unchanged within the spread of the runs. What is left in drilling in
turn is preparing the whole plate again for each hole (about 0.7 ms at
the 64th) and regrouping the loops of its two large faces (0.8 ms). In
the tiled cube the time is spread evenly over preparing, arranging and
rebuilding about 6 µs of work per face. Neither has been made local to
the faces the tool touches yet.

No published Parasolid or OCCT timing of a comparable boolean was looked
for in this pass, so none is set against these.

## Plane cuts of spline walls · 2026-12-14 (Fable)

fac9dce against the commit that adds this section, Apple M4 Max, rustc 1.95.0, release mode, one
thread, `cargo bench -p openkernel-bench --bench sections` (Astra's
benchmark): a cylinder of radius 2 and height 4 cut across at half height
by a block, intersected, subtracted and united, so three booleans to a
sample. Median of seven samples, the machine under other load.

| Case | Before ms | After ms | XT bytes before | after |
| --- | ---: | ---: | ---: | ---: |
| Analytic cylinder | 0.416 | 0.224 | 6,362 | 6,362 |
| Wall a rational spline surface of revolution | 38.535 | 0.767 | 20,835 | 11,695 |
| The same with a moving elliptical section | 69.596 | 1.231 | 22,663 | 11,822 |

The analytic case is unchanged code, so its two figures show the spread
of the machine and nothing else.

What changed, with the rational cylinder after each step:

- 231b407: the plane cuts the wall along a ring of the wall's own, found
  from the control net and not marched (11.5 ms). The files are smaller
  because the edge is a rational B-curve of nine control points where it
  was a chart of marched points.
- 231b407: an edge whose box is clear of the box of the surface's control
  points is not searched for where it meets the surface (3.4 ms, from an
  eight second loop of the same three cuts, not from the benchmark).
- 4d161ed: the rays that sort the faces are met with the surface from
  its kept samples and not by projecting 64 points of each ray onto it
  (1.5 ms).
- The commit with this section: a spline surface of degree below eight
  each way is evaluated from its basis functions and their slopes, held
  on the stack, where each row of control points went through de Boor's
  algorithm in copies of its own (0.77 ms).

What is left is three and a half times the analytic cylinder. Three
quarters of it, measured before the last step, was projecting the points
of each edge onto the spline wall when its outline is drawn, which the
booleans do more than once for a face.

## Booleans on large bodies · 2026-12-14 (Fable)

901a429, Apple M4 Max, rustc 1.95.0, release mode, one thread, `cargo
bench -p openkernel-bench --bench boolean`, `--bench offset` and `--bench
blends`, one run, medians. The figures before are the second run of
7bab24d in the section "Booleans after the first performance changes"
above, measured earlier the same day on the same machine and not run
again beside these, so differences of a tenth are not to be read into.

| Task | 7bab24d ms | 901a429 ms |
| --- | ---: | ---: |
| Bar through a tiled cube of 1,536 faces, unchecked | 9.108 | 2.208 |
| Bar through a tiled cube of 6,144 faces, unchecked | 35.184 | 8.334 |
| Bar through a tiled cube of 24,576 faces, unchecked | 144.961 | 33.348 |
| 16 holes drilled in turn, unchecked | 5.556 | 2.890 |
| 64 holes drilled in turn, unchecked | 64.389 | 32.820 |
| Intersect crossed cylinders (marched) | 0.892 | 0.582 |
| Hollow a block with every edge rounded, closed, 26 faces | 1.326 | 0.863 |
| Hollow a block, one face open | 0.196 | 0.123 |
| Offset a plate with 36 holes, 42 faces | 0.586 | 0.366 |
| Blend, third case of `--bench blends` | 12.940 | 7.364 |

The tiled cube now goes at about 740,000 input faces a second, where it
went at 170,000.

What changed:

- d6c7105: a face whose rough box, made from the boxes of its edges, is
  clear of the other body is not drawn: no polylines of its edges, no
  outline, no accurate box. They are drawn if something asks later, which
  for such a face is only a ray that happens to pass through it. With a
  bar through the cube of 6,144 faces this took preparing the two bodies
  from about 5 ms to 1.8 ms.
- 901a429: the bookkeeping that goes over every edge and face is in
  arrays indexed by piece, vertex and edge, where it was in ordered maps
  and sets with an allocation or several to each entry. In the same case
  arranging went from 5.5 ms to 2.4 ms, sorting the parts from 1.8 ms to
  0.45 ms and building the result from 5.1 ms to 1.1 ms.

Where the 8 ms of the 6,144 face case goes now: preparing 1.8, arranging
2.4 (of which giving every edge its piece 1.1), dividing faces 0.5,
sorting the parts 0.45, choosing 0.9, building 1.1, freeing 0.5. All of
it is still proportional to the whole body and not to what the tool
touches: every edge gets a piece and every face is built again.

### Published figures for other kernels

Looked for on 2026-12-14 with two web searches. Nothing comparable was
found, so no figure of another kernel is set against ours:

- Parasolid: Siemens' public release highlights (v28.1 to v39.0, on
  blogs.sw.siemens.com) speak of performance in general terms, such as
  more operations running on several processors, and give no timings of
  booleans or of anything else, going by the search results. The pages
  themselves were not opened.
- OCCT: no current benchmark by face count turned up. The one set of
  numbers is from a 2008 post on the Open CASCADE notes blog about making
  the intersection stage of its booleans parallel, quoted in the search
  results as CPU time going "from 80secs to 20s, from 30s to 1.4s", with
  speedups of 4 on models of a hundred faces or more and up to 20 on
  models of several dozen
  (https://opencascade.blogspot.com/2008/12/why-boolean-operations-are-so-sloooooow.html).
  The models, the machine and the operations are not ours and the code is
  eighteen years old, so this says only that booleans on bodies of about
  a hundred faces took seconds to tens of seconds there and then. Ours on
  bodies of thousands of planar faces take milliseconds, which is a
  different kind of case: those models were curved and hard.

A fair comparison needs the same bodies run through both, which for OCCT
could be done in the open. That has not been done.

## Tessellation on all threads · 2026-12-14 (Fable)

3026e25 against a0a7d16, Apple M4 Max (14 cores), rustc 1.95.0, release
mode, `cargo bench -p openkernel-bench --bench tessellate`, medians of 7,
both run one after the other. The second column of 3026e25 is a second
run.

| Task | Triangles | a0a7d16 ms | 3026e25 ms | again ms |
| --- | ---: | ---: | ---: | ---: |
| Sphere, chord 0.001 | 22,052 | 10.754 | 10.203 | 10.219 |
| Torus, chord 0.001 | 38,796 | 22.089 | 21.051 | 21.116 |
| Sphere, chord 0.0001 | 222,312 | 145.034 | 137.123 | 136.728 |
| Torus, chord 0.0001 | 384,282 | 284.038 | 270.411 | 271.563 |
| Tiled cube of 1,536 faces | 3,072 | 4.113 | 2.248 | 2.193 |
| Tiled cube of 24,576 faces | 49,152 | 60.701 | 13.443 | 13.762 |
| Plate with 36 holes, chord 0.01 | 2,892 | 1.557 | 0.526 | 0.535 |
| Plate with 36 holes, chord 0.001 | 5,772 | 3.557 | 1.121 | 1.101 |

The cube of 24,576 faces goes at 3.6 million triangles a second, where it
went at 0.8 million. A sphere and a torus are one face each, and one face
is still one thread's work, so they gain only the few percent that
reusing the triangulator's working lists gives.

On one thread the same cube takes 28 ms (measured in a loop of 8 s with
the thread count forced to one, not through the bench): 60 ms became
46 ms by keeping edge data in arrays and finding polylines of straight
edges without probing them for curvature, and 28 ms by reusing the
storage of the triangulation from face to face. The threads take it from
28 ms to 13 ms. That is far from 14 times: the points of the edges are
numbered and the faces put back in order on one thread, and what is left
on each thread is mostly small allocations, which the system allocator
serves slowly from many threads at once.

The mesh is the same for any number of threads, point for point; a test
holds that for 1, 2, 3 and 8.

### Large faces · 2026-12-14 (Fable)

371fe39 against 3026e25 above, same machine and command, one run.

| Task | Triangles | 3026e25 ms | 371fe39 ms | Triangles a second |
| --- | ---: | ---: | ---: | ---: |
| Sphere, chord 0.001 | 22,052 | 10.203 | 3.165 | 7.0 million |
| Torus, chord 0.001 | 38,796 | 21.051 | 5.418 | 7.2 million |
| Sphere, chord 0.0001 | 222,312 | 137.123 | 28.387 | 7.8 million |
| Torus, chord 0.0001 | 384,282 | 270.411 | 53.023 | 7.2 million |
| Tiled cube of 24,576 faces | 49,152 | 13.443 | 13.803 | 3.6 million |
| Plate with 36 holes, chord 0.001 | 5,772 | 1.121 | 1.108 | 5.2 million |

A sphere of 112,339 points was counted while looking for the time: its
points went in at 21 flips each, with a lookup among the constrained
edges at every edge looked at. Three things changed, taking the sphere at
chord 0.0001 from 143 ms to 82, 66 and 29 ms in a loop:

- An edge is looked up among the constraints only if both its ends are
  ends of some constraint, which points inside a face never are.
- Grid points go in from coarse to fine: every point at the widest
  spacing that fits, then those between at half the spacing, and so on.
  Row by row, each point undid long thin triangles left by the row
  before.
- Going from coarse to fine puts new points exactly on edges between
  older ones, which sends the orientation test to its exact branch far
  more often. That branch allocated; it now adds up on the stack, and
  where the differences of the coordinates are exact, as they mostly are
  for neighbours on a grid, it is two exact products and not six.

The coarsest cases (sphere and torus at chord 0.01) are left out of the
table: they are the first the bench runs and their medians moved between
1.2 and 2.9 ms from run to run, while the same sphere meshed in a loop
takes 0.36 ms.

## Quarter bend exchange · 2026-12-14

`cargo bench --locked -j1 -p openkernel-bench --bench path_exchange`
on Apple silicon, rustc 1.95.0. Shared tree based on 46b9470 with
concurrent core offset work. One warm-up then seven samples in memory.
The one-minute host load rose from 211 to 229. These measurements
exercise the benchmark and show substantial scheduling noise.

| Sweep tolerance | Format | Bytes | Write median ms (range) | Read median ms (range) |
|---|---|---:|---:|---:|
| 1e-4 | XT | 12,337 | 0.203 (0.194–0.435) | 0.414 (0.407–0.645) |
| 1e-4 | STEP | 17,529 | 0.141 (0.130–0.220) | 0.412 (0.394–1.779) |
| 1e-6 | XT | 22,495 | 0.351 (0.338–0.385) | 0.826 (0.806–1.338) |
| 1e-6 | STEP | 30,841 | 0.221 (0.206–0.658) | 0.795 (0.781–3.892) |
| 1e-8 | XT | 84,560 | 1.277 (1.185–11.082) | 8.665 (3.178–21.114) |
| 1e-8 | STEP | 113,245 | 0.774 (0.622–28.450) | 3.082 (2.953–10.308) |

The circular section of radius 1 travels a quarter circle of radius 4.
Each decoded model must have three faces and two vertex-free edges,
volume 2π² and area 4π² + 2π within 20 times the sweep tolerance
relative. Those checks, deterministic output and XT comparison by ID
are outside the timers. No matched Parasolid timing is available.

## Compact XT unit components · 2026-12-14

Release builds on Apple silicon with rustc 1.95.0, 23e517c plus shared
offset work, before and after omitting the redundant exponent on ±0
and ±1. The default `xt_large` grid has 6,144 faces. Saved binaries ran
in the order after, before, before, after. Each run checked byte
determinism and equivalence by ID and took seven samples after warm-up.

| Encoding | Bytes | Save medians ms | Load medians ms | Round trip medians ms |
|---|---:|---:|---:|---:|
| Exponents | 4,516,374 | 295.155, 254.549 | 235.879, 196.179 | 442.103, 431.964 |
| Compact | 4,314,185 | 232.105, 256.258 | 150.740, 189.017 | 411.008, 447.815 |

The stream shrank 4.48%. The one-minute host load was 81–86 at the
start of each run. Individual compact saves varied from 82 to 343 ms.
The timings do not establish a performance advantage.

## XT part arrays · 2026-12-14

`XT_PARTS=1024 cargo bench --locked -p openkernel-bench --bench xt_large`
loads 1,024 independent translated blocks from one 4,704,618 byte file.
The harness checks body order and compares every entity by ID after
warm-up and each of seven timed reads. The manual CI benchmark includes
this case.

On Apple silicon, rustc 1.95.0, release builds of df84aaf and the same
tree with compact local record indices, run in the order below. User CPU
time from `/usr/bin/time -p` covers the entire process, including model
construction, writing and comparisons. The load median excludes those.

| Reader | Median load ms | Range ms | User CPU s |
|---|---:|---:|---:|
| Original | 157.228 | 86.451–189.869 | 0.81 |
| Compact | 122.338 | 54.390–202.486 | 0.59 |
| Compact | 129.036 | 109.814–191.044 | 0.63 |
| Original | 186.627 | 139.305–205.029 | 0.83 |

Both paired runs used less CPU and had lower medians. Wall times overlap
under heavy load (one-minute load average 108). These local figures
do not establish a speed ratio against another kernel.

## XT writer chains · 2026-12-14

`XT_WRITES=24 cargo bench --locked -p openkernel-bench --bench xt_large`
writes the same 6,144-face tiled cube 24 times. Warm-up reads back and
compares the full topology by ID. Every timed output must equal that
4,314,185-byte stream byte for byte. The comparisons are outside the
save timer. The manual performance workflow runs this case.

On Apple silicon, rustc 1.95.0, with the same benchmark on 2909c23
and on that revision with paged writer links, in run order below.
`/usr/bin/time -p` on the release executable includes fixture creation,
warm-up and validation.

| Writer | Median save ms | Range ms | Process user CPU s |
|---|---:|---:|---:|
| Hash maps | 250.999 | 81.596–400.404 | 2.43 |
| Paged links | 224.897 | 66.185–326.052 | 1.98 |
| Paged links | 217.903 | 89.506–344.263 | 1.98 |
| Hash maps | 234.539 | 108.960–366.290 | 2.38 |

Mean process user CPU fell 17.7%. The one-minute load average was
70–75 and elapsed times overlap. The blend, offset and Boolean exchange
benchmarks passed validation on both builds. Their wall times varied
too widely for a general speed claim. There is no matched Parasolid
timing in this comparison.

## Mass properties of bands · 2026-12-14 (Fable)

`mass_properties` in a release build, mean of 20 runs on one thread, before
(2813db2) and after summing across the shorter parameter direction. The
machine was under heavy load from other work (load average 65 to 100), so
the ratios mean more than the times. Volumes agree to 14 digits.

| Body | Faces of note | Before | After |
|---|---|---|---|
| Cylinder, radius 1, height 2 | one cylinder, two planes | 0.933 ms | 0.096 ms |
| Prism lofted through a lobed cubic outline | wall of 15 × 2 control points | 4.87 ms | 1.17 ms |
| The prism offset outwards by 0.1 | fitted wall of degree 5 × 1 | 774 ms | 9.2 ms |
| The prism with its top rim rounded, radius 0.2 | fitted blend of 294 × 3 control points | 2,838 ms | 20.4 ms |

Before, every quadrature point on a rim summed the integrand all the way
round the face to reach it: the cost grew as the square of the number of
spans round a band. Now a rim that keeps to one value of the other
parameter sums across the band only.

## Fitted blend and offset exchange · 2026-12-14

`cargo bench --locked -p openkernel-bench --bench fitted_exchange`
lofts a three-lobed cubic prism of height 4, offsets it by 0.1 or
rounds both rims at radius 0.2. Each I/O timer includes a save and
load of the same model. One warm-up precedes seven samples. Mass
medians pool the 14 decoded bodies, one per format per sample.

Both formats must preserve counts, validity, centre, area and volume.
XT must also preserve the graph by ID. The controls extrapolate the
area and perimeter of the original section from inscribed polygons.
Integrating the change in perimeter with signed distance gives the cap
areas and volumes, including the two quarter-circle blends.

Apple silicon, rustc 1.95.0, 05fc2e5 plus this benchmark.
Local elapsed medians in ms under load (one-minute load average 62).

| Case | Solve | XT | STEP | Mass | XT bytes | STEP bytes |
|---|---:|---:|---:|---:|---:|---:|
| Offset | 3.589 | 4.584 | 5.172 | 3.674 | 38,345 | 53,453 |
| Both rims | 52.950 | 35.669 | 39.113 | 30.617 | 244,235 | 321,025 |

## Matched local builds · 2026-12-14

Use the binary-only environment from REFEREE.md. Build the release
helper with `cargo build --locked --release -p openkernel-step --example referee`
and run `.referee/venv/bin/python -B onshape-referee/perf.py`.
The manual performance workflow runs this comparison too.

Time complete in-memory construction, including creation of the input
primitives. Each run discards one warm-up then takes 31 samples per
fixture. After timing, each body must pass validity, topology and mass
checks against its counterpart, including the inertia tensor. Process
startup, result destruction, STEP and network I/O are outside the timers.
OpenKernel runs compiled Rust. OCCT runs via Python bindings, including
their call overhead. Both use the defaults in the referee, with distances
in metres and millimetres respectively. The measured paths include
different validation and tolerance choices and OCCT's rejoin explicitly
simplifies the result.

Consecutive runs on Apple silicon, rustc 1.95.0, cadquery-ocp 8.0.1.1.0,
CPython 3.12, 1e8d236 plus timing mode. One-minute load average 66.

| Fixture | OpenKernel median ms | Range | OCCT median ms | Range |
|---|---:|---:|---:|---:|
| bore | 0.132 | 0.128–0.349 | 1.020 | 0.894–2.618 |
| lens | 0.050 | 0.049–0.096 | 0.672 | 0.620–2.274 |
| union | 0.054 | 0.050–0.174 | 0.685 | 0.639–1.644 |
| rejoined | 0.363 | 0.362–0.471 | 3.897 | 3.404–12.195 |
| rims | 0.566 | 0.535–0.709 | 0.392 | 0.330–4.900 |
| rounded | 9.038 | 8.900–12.134 | 3.100 | 2.874–165.618 |
| offset | 0.018 | 0.015–0.080 | 0.729 | 0.473–45.721 |

| Repeat | OpenKernel median ms | Range | OCCT median ms | Range |
|---|---:|---:|---:|---:|
| bore | 0.228 | 0.132–0.611 | 1.311 | 0.962–57.168 |
| lens | 0.057 | 0.049–0.210 | 0.985 | 0.631–46.026 |
| union | 0.053 | 0.049–0.278 | 0.742 | 0.648–1.785 |
| rejoined | 0.371 | 0.366–0.915 | 12.840 | 3.724–61.920 |
| rims | 0.540 | 0.535–0.635 | 0.488 | 0.364–4.144 |
| rounded | 20.862 | 8.966–65.380 | 3.292 | 2.965–38.304 |
| offset | 0.017 | 0.016–0.048 | 1.091 | 0.603–14.751 |

The Boolean and offset medians favour OpenKernel on these small inputs.
Both blends favour OCCT. The spread, especially for rejoining and
rounding, makes ratios unreliable. This comparison provides no timing
against Parasolid.

## Repeated point and ray queries · 2026-12-14

`cargo bench --locked -p openkernel-bench --bench probe`, Apple silicon,
Rust 1.95.0, release mode, one thread. Both binaries were built on 01689e0 with the
new probe benchmark, before rebasing over the crossing-ellipse fix. Each batch
asks 128 questions of one warmed Probe on a unit cube. The points are
one unit above the top face, the rays vertically down. Every ray must
hit exactly twice and the nearest point must equal the first hit. These
checks and result destruction are outside the timers. Each column gives
two medians in ms, seven samples each, run order linear, indexed,
indexed, linear.

| Faces | Batch | Linear ms | Indexed ms |
|---:|---|---:|---:|
| 6 | rays | 0.048, 0.044 | 0.046, 0.045 |
| 6 | nearest | 0.048, 0.044 | 0.045, 0.044 |
| 1,536 | rays | 1.274, 1.269 | 0.257, 0.219 |
| 1,536 | nearest | 5.250, 18.971 | 0.212, 0.180 |
| 24,576 | rays | 131.271, 223.475 | 0.600, 0.580 |
| 24,576 | nearest | 611.952, 1024.113 | 0.347, 0.336 |

Previously a ray tested every face box and each point sorted all the
boxes. At 64 or more faces the second ray or nearest query builds a
tree over them. The second ray on a fresh probe, including that build,
took 0.243 and 0.222 ms at 1,536 faces and 5.439 and 5.450 ms at
24,576. This extra cold timer ran on the indexed build only. Probe
construction is separate and unchanged. One question pays no tree cost.

The host was heavily loaded (one-minute load average around 90).
At 24,576 faces individual ray batches ranged from 16.035 to 325.736 ms
linear and 0.528 to 62.562 ms indexed. Nearest batches ranged from
435.113 to 1516.133 ms linear and 0.305 to 8.730 ms indexed. Avoid
inferring a fixed speed ratio from these elapsed times.

As a scheduling check, rerunning the saved executables in the same
order gave whole-process user CPU times of 1.566, 0.475, 0.472 and
1.586 seconds (wait4). Peak resident sizes were 73.5, 105.5, 89.6 and
68.8 MiB. These include cube construction and all checks. The indexed
harness also builds and drops seven cold trees per size alongside the
warm probe, so the process peaks do not isolate tree storage.

For scale, the [LIRIS thickness study, figures 7 and 10](https://liris.cnrs.fr/Documents/Liris-6671.pdf#page=5)
reports 23 patch tests per ray for Lens and 47 for Mask, with 69.5
and 43.8 seconds of preprocessing respectively. Those GPU measurements
cover trimmed bicubic patches and millions of thickness rays. Our
213,000–221,000 rays/s on the largest cube count complete CPU queries
returning all hits on planar faces. The workloads do not give a
cross-kernel speed ratio. No matched published Parasolid timing was found.

## Sharing tessellation boundary points · 2026-12-14

Every worker used to copy all the points on the body's edges and hold
its copy until final assembly. Workers now borrow one slice and store
only the points they add. For the 64 × 64 tiled cube this eliminates
24,578 × 24 bytes per worker, or 7.88 MiB of copied coordinates with
14 workers. This is payload arithmetic, independent of allocator overhead.
Single-worker jobs skip reordering and a face with no edge points can
return its point buffer directly.

`cargo bench --locked -p openkernel-bench --bench tessellate`, Apple
silicon, Rust 1.95.0, release mode. The control preceded the rebase
over the crossing-ellipse fix and the changed build includes that fix.
All ten meshes were closed with unchanged triangle counts. Seven-sample
elapsed medians on the large cube were 46.368 ms before (18.024–64.785)
and 43.965 ms after (21.447–76.741). The fine torus moved from 228.232
to 725.548 ms under heavy load. These runs do not establish a speedup.

A separate release check meshed a unit sphere, a torus of radii 2 and
0.5, a unit-radius cylinder of height 3 and the large cube at chord
0.0005 and angle 0.25 radians. Hashes of the triangle and face indices
and all point and normal coordinate bits agreed on every body. In order
before, after, after, before, process user CPU seconds were 0.435,
0.405, 0.406, 0.408 and peak resident MiB were 77.55, 57.67, 80.27,
91.58 (wait4, including construction and checks). Peak memory varies
more than the size of the copies removed.

## Boolean sweep candidates · 2026-12-15

For two identical 80-sided prisms extruded 100 units along X, 6,722
face pairs overlap on X alone. Choosing the axis by relative face
width leaves 796 candidates. The same 562 pairs survive all three axes.
These are counts of distinct box pairs, independent of elapsed time.
Reproduce the comparison against exhaustive search with
`cargo test -p openkernel-model --lib sweep_matches`. The test also
checks end gaps on both sides of the tolerance.

## Offsetting large prisms · 2026-12-15

Run `cargo bench --locked -p openkernel-bench --bench offset` in release
mode. Each regular prism has circumradius 10 and height 4. Offsetting by
0.1 adds 0.1 to the apothem and increases the height to 4.2. Each run
checks the volume against the regular polygon area times that height,
outside the timed interval.

| Sides | Before (ms) | Index incident faces (ms) | Also batch geometry cleanup (ms) |
| ---: | ---: | ---: | ---: |
| 256 | 7.005 | 3.981 | 4.238 |
| 1,024 | 52.486 | 30.177 | 19.520 |
| 2,048 | 133.697 | 94.538 | 37.659 |

These are local elapsed medians of nine samples after one warmup per
case. The 2,048-side ranges before and after both changes were
118.720–153.208 ms and 37.199–39.533 ms. Machine load varied. On the
smallest case the extra cleanup change alone showed no clear benefit.

## Matching edges and merging faces in Boolean cuts · 2026-12-15

`cargo bench --locked -p openkernel-bench --bench boolean` subtracts
a square bar from each tiled cube in release mode. The operation has
the topology checker disabled. Each result is checked against the
expected volume outside the timed region. Local elapsed medians of
nine operations per case were as follows.

| Cube faces | Before (ms) | After (ms) |
| ---: | ---: | ---: |
| 1,536 | 3.614 | 3.129 |
| 6,144 | 13.008 | 11.575 |
| 24,576 | 53.867 | 48.808 |

The largest case ranged from 53.276 to 57.109 ms before and 47.194
to 51.987 ms after. The edge index omits pieces with an endpoint
exclusive to one body. Face merging skips surfaces with no counterpart
on the other body. Timings depend on load and the overlap pattern.
A single hole in a six-face plate took 0.147 ms in both runs.

### 2026-12-15 · Boolean cuts through 55,296 faces

The bar benchmark now includes a 96 × 96 grid on each cube face.
Temporary stage timers on that case gave medians of 36.3 ms preparing
the operands, 39.6 ms arranging intersections and 30.4 ms assembling
the output. Within preparation, inserting edges took 12.4 ms and the
face loop including box construction took 21.3 ms. These timings came
from a separate profiling run.

The table compares uninstrumented release runs before and after indexing
the live input edges and vertices by arena slot. Each median covers nine
cuts with the topology checker disabled and volume verified outside
the timer. The units are milliseconds.

| Cube faces | Before | After |
| ---: | ---: | ---: |
| 1,536 | 3.337 | 2.510 |
| 6,144 | 13.019 | 8.304 |
| 24,576 | 53.891 | 33.886 |
| 55,296 | 114.849 | 78.991 |

The largest case ranged from 113.450 to 127.312 ms before and 77.365
to 84.008 ms after. Small cases varied in both directions. Drilling a
single plate took 0.142 and 0.180 ms, respectively. Sparse inputs now
use an index per arena slot, including deleted entries.

### 2026-12-15 · Repeated holes

The Boolean bench compares drilling a plate in sequence with combining
the cutters in a balanced tree and subtracting once. Both timers include
cylinder construction. Five runs per case, checker off, final volume
verified. The 4 × 4 pattern took 6.005 ms sequentially and 5.515 ms
together. The 8 × 8 pattern took 82.069 and 35.033 ms respectively.
These are local medians from the same run. Inputs with intersecting or
tangent tools can have different costs and intermediate topology.

### 2026-12-15 · Rational surface grid

The `sections` bench evaluates 513 × 257 points on a rational toroidal
patch. Over nine release runs the scalar median was 13.750 ms and the
grid median was 0.732 ms. Every coordinate was compared for equality
outside the timers. This measures evaluation alone. In a search the
sample cloud is built once, and subsequent queries can reuse it.

### 2026-12-15 · Boolean assembly and vertex merging

On the 55,296-face cut, temporary stage timers gave median times of
23.55 ms in assembly (8.76 ms shaping edges), 21.81 ms arranging the
intersections (5.66 ms merging vertices), 13.17 ms preparing the inputs
and 8.23 ms classifying. The table uses separate uninstrumented release
runs. Each entry is the median of nine cuts in milliseconds with the
topology checker disabled and volume checked outside the timer.

| Cube faces | Baseline | Reuse assembly tables and borrow runs | Also chain points in grid cells |
| ---: | ---: | ---: | ---: |
| 1,536 | 2.410 | 2.387 | 2.341 |
| 6,144 | 8.298 | 7.916 | 8.488 |
| 24,576 | 34.212 | 33.103 | 32.659 |
| 55,296 | 81.721 | 77.031 | 75.819 |

The largest cut improved by 7.2% overall. Its ranges overlapped
(80.633–92.166 ms before and 74.700–93.859 ms after). The 6,144-face
case got slightly slower. The grid now stores one previous index per
point, including isolated points, and visits collisions in reverse order.
Transitive merging still selects the earliest point as representative.

### 2026-12-15 · Matched STEP exchange and cold tessellation

The benchmark uses a one-metre square plate with nine through holes and
unit cubes with 8, 16 or 32 subdivisions per side. Both readers receive
the same OpenKernel AP214 bytes. Each writer and mesher starts with its
own kernel's import. OpenKernel measures XT separately because the local
OCCT binary has no matching XT reader or writer.

```sh
cargo build --release --locked -p openkernel-bench --features rayon --example exchange_perf
RAYON_NUM_THREADS=4 python3 -B onshape-referee/exchange_perf.py \
  "${CARGO_TARGET_DIR:-target}/release/examples/exchange_perf" --parallel
```

Use the Python environment from `onshape-referee/requirements-occt.txt`.
Optional positional arguments after the executable select cases, for
example `plate 16`. The manual benchmark workflow also runs the suite.

Local run on macOS arm64 at `5f38446`, Rust 1.93.1 release, four Rayon
workers and cadquery-ocp-novtk 8.0.1.1.0 with OCCT parallel meshing
enabled. OCCT chooses its own thread count. Values are elapsed milliseconds,
median (minimum–maximum) of five runs after one warmup. Excludes process
startup, filesystem I/O and separate verification. The Python binding,
in-memory stream and transfer setup are inside the OCCT times. These are
end-to-end API measurements on synthetic inputs. They do not isolate
native algorithm costs or predict speed on arbitrary customer files.

| Model | Faces | Task | OpenKernel ms | OCCT ms |
|---|---:|---|---:|---:|
| plate | 15 | step_read | 0.338 (0.336–0.349) | 6.282 (5.827–6.631) |
| plate | 15 | step_write | 0.189 (0.186–0.194) | 3.190 (3.010–3.281) |
| plate | 15 | mesh | 0.670 (0.640–0.796) | 7.739 (6.918–8.128) |
| plate | 15 | xt_read | 0.217 (0.206–0.230) | — |
| plate | 15 | xt_write | 0.195 (0.191–0.219) | — |
| 8 | 384 | step_read | 4.900 (4.670–4.999) | 72.601 (72.383–77.092) |
| 8 | 384 | step_write | 3.040 (2.963–3.173) | 35.831 (35.124–36.702) |
| 8 | 384 | mesh | 0.557 (0.539–0.566) | 15.798 (15.423–17.217) |
| 8 | 384 | xt_read | 3.783 (3.702–4.185) | — |
| 8 | 384 | xt_write | 3.354 (3.284–3.422) | — |
| 16 | 1536 | step_read | 18.843 (18.614–21.393) | 332.499 (299.453–347.187) |
| 16 | 1536 | step_write | 16.007 (14.698–16.381) | 163.391 (148.088–181.645) |
| 16 | 1536 | mesh | 1.721 (1.479–2.640) | 66.919 (63.191–75.832) |
| 16 | 1536 | xt_read | 17.627 (17.390–22.626) | — |
| 16 | 1536 | xt_write | 16.243 (15.811–18.139) | — |
| 32 | 6144 | step_read | 86.677 (82.925–89.751) | 1244.917 (1240.164–1292.476) |
| 32 | 6144 | step_write | 62.306 (60.070–77.553) | 639.676 (624.655–648.034) |
| 32 | 6144 | mesh | 6.717 (6.255–7.246) | 240.948 (234.064–247.027) |
| 32 | 6144 | xt_read | 92.396 (75.650–99.626) | — |
| 32 | 6144 | xt_write | 79.460 (75.227–80.791) | — |

Both readers check one valid solid, face count, area and volume. We
verify the OCCT writer by reimporting each output locally and sending
the warmup result to OpenKernel. Rust checks each write against a
validated reference string. The mesh chord setting is 0.5 mm in each
kernel and the angle is 0.2 radians. OCCT triangulations are cleared
before timing. The harness checks triangle coverage on every OCCT face
and closure in OpenKernel. The two meshers can produce different
triangles with those settings.

#### Isolated changes

Seven-sample release medians on the same 6,144-face cube, using the
existing `xt_large` and `step_large` benches before and after the writer
changes. Each bench reads the file its own writer produced.

| Format | Bytes before → after | Write ms | Read ms |
|---|---:|---:|---:|
| XT | 4,314,185 → 4,314,185 | 81.671 → 68.889 | 75.232 → 73.082 |
| STEP | 5,993,894 → 5,049,921 | 68.081 → 59.902 | 118.684 → 100.245 |

The XT writer indexes internal handles by arena slot. STEP writes
topology directly and shares the six axis directions. The smaller STEP
file accounts for part of the read improvement. Separate runs show host
load variation, especially in single-body XT import.

With `XT_PARTS=512`, median import was 31.471 ms initially, 22.029 ms
with four Rayon workers and 21.247 ms after reusing the visited-record
table. The two parallel ranges overlap. The reader still parses the
transmit and validates links before parallel body conversion.

#### Thread-count check on fixed input

Ran the same `exchange_perf 32 fixed.step` executable four times with
`RAYON_NUM_THREADS` set to 1, 4, 4 and 1. All four generated inputs
had the same SHA-256 digest. Each entry below pools ten measured calls.
The first sequence overlapped other work. For example, the serial STEP
writer took 63.419 ms in the one-worker runs and 80.493 ms in the
four-worker runs even though that writer uses no parallel code.

| Run | STEP read, 1 worker | STEP read, 4 workers | Mesh, 1 worker | Mesh, 4 workers |
|---|---:|---:|---:|---:|
| Shared host | 103.368 | 105.913 | 11.720 | 7.611 |
| Shared build lock held | 109.525 | 87.926 | 11.537 | 5.683 |

Holding the shared Cargo lock excluded other cooperating builds. STEP
reads took 100.549–118.038 ms with one worker and 83.832–94.390 ms
with four. Mesh times were 10.734–13.747 and 5.284–6.473 ms. Single-body
XT imports remained serial (84.309 and 86.578 ms medians). The first
run illustrates why thread counts alone cannot predict elapsed time.

### Peak memory of a single tiled solid

```sh
cargo build --locked --release -p openkernel-bench --features rayon --example large_model
python3 crates/bench/peak_memory.py "${CARGO_TARGET_DIR:-target}/release/examples/large_model" 32 64
```

On macOS and Linux, each cell reports the median of three fresh processes
per worker budget. Times cover the Rust operation only, including any
pool initialization it triggers. MiB is peak resident memory from
`wait4` over the whole child, including inputs, fixture construction
for writes, cuts and meshes, file I/O and validation. The build row
gives context for those costs. Peaks cannot be subtracted to isolate
allocations. Reads start from disk without constructing a second cube.
Each format's files must have identical hashes across repeats and worker
counts. Reads check topology, face count, volume and area. Meshes check
closure and volume. The square cut checks topology and analytic volume.

Local release sample at 34b49cb with the shared build lock held. Each
cube has six grids of n × n planar faces. The Rayon budget applies to
eligible reads and meshing. Construction, writes and cuts are controls.

| Faces | Task | 1T ms | 1T MiB | 4T ms | 4T MiB |
|---:|---|---:|---:|---:|---:|
| 6144 | build | 57.58 | 17.2 | 57.77 | 17.2 |
| 6144 | xt_write | 71.12 | 51.6 | 70.88 | 51.6 |
| 6144 | step_write | 61.50 | 23.7 | 61.28 | 23.0 |
| 6144 | xt_read | 75.81 | 40.0 | 67.95 | 40.1 |
| 6144 | step_read | 110.76 | 74.2 | 83.73 | 77.6 |
| 6144 | mesh | 11.37 | 21.9 | 8.55 | 22.8 |
| 6144 | cut | 54.46 | 35.7 | 55.53 | 36.6 |
| 24576 | build | 239.57 | 62.1 | 237.68 | 60.7 |
| 24576 | xt_write | 306.04 | 195.3 | 304.64 | 196.0 |
| 24576 | step_write | 255.37 | 82.8 | 255.42 | 81.1 |
| 24576 | xt_read | 339.89 | 161.5 | 296.74 | 161.5 |
| 24576 | step_read | 451.00 | 289.0 | 345.54 | 303.8 |
| 24576 | mesh | 45.06 | 82.5 | 22.75 | 85.1 |
| 24576 | cut | 230.45 | 128.1 | 227.14 | 127.4 |

### Matched Booleans and cold meshes

```sh
cargo build --locked --release -p openkernel-bench --features rayon --example boolean_perf
python3 -m pip install -r onshape-referee/requirements-occt.txt
RAYON_NUM_THREADS=4 python3 -B onshape-referee/boolean_perf.py \
  "${CARGO_TARGET_DIR:-target}/release/examples/boolean_perf" union bore lens 8 16 32 --parallel
```

Both kernels import the same two AP214 operands before timing a union of
overlapping blocks, a cylindrical through bore, the intersection of unit
spheres or a square through cut in a tiled unit cube (grid size shown).
OpenKernel uses its checked default. OCCT uses the public Fuse, Cut and
Common constructors and Shape retrieval. Outside the timers, both kernels
check solid validity and compare volume, area and centre with the reference
properties. Volumes also have independent closed-form checks in Rust.

Both meshers reload the **same OpenKernel result file**. The face counts
refer to that input. OCCT clears its triangulations before each sample.
Both request 0.5 mm and 0.2 radians and must reproduce volume within 1%.
OpenKernel checks closure. OCCT checks that every face has triangles.
Triangle counts show the tessellators' different interpretations of the
tolerances. These are timings at matched settings, with no claim of equal
approximation error.

Local release medians (range) over five samples following one warm-up.
OK uses a four-worker Rayon pool. OCCT uses the pinned offline binary
through Python with native parallel meshing enabled, with its own thread
budget. Boolean timings include each API's internal checks. Differences
in API overhead matter on small inputs.

| Case | Faces OK/OCCT | Triangles OK/OCCT | OK Boolean ms | OCCT Boolean ms | OK mesh ms | OCCT mesh ms |
|---|---:|---:|---:|---:|---:|---:|
| union | 12/12 | 36/36 | 0.157 (0.144–0.239) | 2.131 (2.107–2.298) | 0.033 (0.031–0.035) | 0.941 (0.892–0.986) |
| bore | 7/7 | 300/416 | 0.146 (0.137–0.176) | 1.500 (1.463–1.662) | 0.222 (0.199–0.283) | 1.198 (1.167–1.366) |
| lens | 2/2 | 29446/13376 | 0.068 (0.061–0.097) | 25.092 (24.645–25.382) | 8.063 (8.028–8.073) | 29.008 (28.178–30.275) |
| 8 | 386/386 | 804/804 | 3.418 (3.123–3.736) | 26.633 (25.924–26.982) | 0.638 (0.598–0.698) | 15.558 (15.470–15.840) |
| 16 | 1522/1522 | 3092/3092 | 13.428 (13.239–13.536) | 97.082 (94.720–98.776) | 1.329 (1.131–1.675) | 59.930 (58.415–62.269) |
| 32 | 6050/6050 | 12180/12180 | 52.751 (52.485–53.873) | 398.744 (391.687–407.462) | 4.074 (3.916–4.319) | 228.919 (228.048–248.149) |

### STEP allocation follow-up

The initial peak memory table predates a change to reserve space for
common Part 21 argument counts. For instance, each oriented edge has
five fields and previously grew a vector from four slots to eight.
These sizes are hints only. The parser still accepts other field counts.

A follow-up used the same STEP bytes for both builds, with SHA-256
checked after every run. The order was before, after, after, before,
before, after. Each entry is a median over three fresh processes with
four Rayon workers and the same build lock.

| Faces | Before MiB | After MiB | Before ms | After ms |
|---:|---:|---:|---:|---:|
| 6,144 | 77.1 | 67.5 | 84.01 | 82.33 |
| 24,576 | 302.9 | 264.8 | 349.33 | 334.15 |

The memory decrease also held across the full profiling run (303.8 to
264.5 MiB on the larger model). Time varied more across runs (345.54 to
350.52 ms there). An independent trial of dropping the XT record table
early during export showed no comparable decrease (194.8 to 195.5 MiB)
and was discarded.

### Spherical lens density follow-up

Re-ran the matched lens at 0.5 mm and 0.2 radians after changing the
spherical grid and mapping polar caps to disks. The original STEP result
had 29,446 triangles. The new mesh had 7,034, took 2.812 ms (2.706–3.020)
and was closed. OCCT emitted 13,376 triangles in 30.375 ms (28.420–31.621).
The meshers use their own thread budgets as above.

The Rust regression covers both sphere frames. It checks the point on
each triangle closest to the centre, including the perpendicular foot
inside an acute triangle, and the maximum normal turn. The axis-aligned
cap (the STEP frame) peaked at 0.496181 mm and 0.063007 radians rounded
up. The transverse frame gave 7,446 triangles and stayed below the same
limits. OCCT's count is a comparison at the same requested settings.
The geometric bound was checked on the OpenKernel meshes only.

### XT layouts in a shared Rayon pool

The same release executable ran seven validated loads for each row at
one and four workers. Use `cargo bench --locked -p openkernel-bench
--features rayon --bench xt_large` with `RAYON_NUM_THREADS` set to
1 or 4 and the case settings below.

| Settings | Bytes | One worker ms | Four workers ms |
|---|---:|---:|---:|
| XT_PARTS=1024 | 4,704,618 | 64.726 (62.988–67.688) | 29.303 (26.603–33.253) |
| XT_SPANS=256 XT_CONSTRUCTION=1 | 5,655,696 | 13.630 (13.552–15.033) | 8.697 (8.476–8.829) |
| XT_INSTANCES=100000 | 12,554,297 | 103.298 (97.141–116.961) | 53.781 (46.124–61.973) |

The multipart result includes body decoding as well as record parsing.
The second case isolates a large rational control net on a solid as
construction geometry, avoiding projections of edges onto the spline.
It checks every control, weight and knot after import. The assembly row
uses a later build supporting interleaved transforms. It checks the
shared definition, placement and instance IDs after each read. The
serial writer varied from 55.293 to 63.265 ms between these runs, so
small timing differences should be treated with caution.

### Enclosure features and rational panels

```sh
cargo build --locked --release -p openkernel-bench --features rayon --example curved_perf
python3 -m pip install -r onshape-referee/requirements-occt.txt
RAYON_NUM_THREADS=4 python3 -B onshape-referee/curved_perf.py \
  "${CARGO_TARGET_DIR:-target}/release/examples/curved_perf" fillet tray 16 48 --parallel
```

- **Fillet** rounds all 12 edges of a 120 × 80 × 30 mm enclosure blank
  at 6 mm radius in one call. Eight spherical corners meet the cylinders.
- **Tray** starts with only the four vertical edges rounded at 6 mm.
  Remove the top and shell inward by 2 mm. The shell operation includes
  the floor and the four smaller inside radii.
- **16 and 48** use a solid with a rational free-form roof on a 2 m
  square base. The grid size gives the spans per direction. Degrees 3
  and 2 give 342 and 2,550 weighted poles respectively. The surface
  supports the face and participates in meshing and mass checks.

Feature timing uses the same AP214 blanks with edge or lid selection
outside the timer. OCCT includes builder setup, adding edges, execution
and result retrieval. OpenKernel checks analytic volumes for the rounded
box and hollow tray. The read and mesh tasks use identical AP214 result
bytes in both kernels. Reads include transfer and exclude filesystem I/O.
Both readers verify topology, face count, volume, area and centre. Mass
checks are outside all timers. Each cold mesh requests 0.2 radians and
0.05 mm on the enclosure or 0.5 mm on the panels. Every mesh must
reproduce the solid volume within 1%. OpenKernel checks watertightness
and OCCT checks every face for triangles.

Local release medians (range) over five calls after warm-up with four
Rayon workers and OCCT's native parallel mesher using its own budget.
The Python binding overhead is included. The panels show why reporting
mesh size alongside time matters even at the same nominal settings.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| fillet | 26 | feature | 10.033 (9.724–10.131) | 11.657 (11.525–12.375) | — |
| fillet | 26 | read | 0.370 (0.369–0.387) | 6.724 (6.566–6.970) | — |
| fillet | 26 | mesh | 0.767 (0.759–0.835) | 2.522 (2.222–2.756) | 2316/2804 |
| tray | 19 | feature | 0.539 (0.529–0.562) | 4.267 (3.771–5.381) | — |
| tray | 19 | read | 0.324 (0.320–0.335) | 6.621 (6.490–6.829) | — |
| tray | 19 | mesh | 0.196 (0.187–0.250) | 2.035 (1.994–2.182) | 284/540 |
| 16 | 6 | read | 0.466 (0.440–0.479) | 3.555 (3.509–3.629) | — |
| 16 | 6 | mesh | 5.993 (5.823–6.024) | 20.327 (20.045–21.651) | 7332/3884 |
| 48 | 6 | read | 2.649 (2.564–2.861) | 9.360 (9.305–9.405) | — |
| 48 | 6 | mesh | 6.040 (5.918–6.085) | 31.672 (31.181–32.246) | 7460/4126 |

## Rational panel mesh accuracy

The previous table records the original mesher. The comparison below
uses the same panels and reloaded AP214 bytes. Use the offline OCCT
environment above and a release build with Rayon.

```sh
export RAYON_NUM_THREADS=4
cargo build --locked --release -p openkernel-bench --features rayon --example panel_perf --example mechanical_perf
bin="${CARGO_TARGET_DIR:-target}/release/examples"
python -B onshape-referee/panel_perf.py "$bin/panel_perf" --parallel
python -B crates/bench/panel_memory.py "$bin/panel_perf" --chord 0.05
python -B onshape-referee/mechanical_perf.py "$bin/mechanical_perf" --parallel --memory 3
```

Each kernel receives the same absolute chord request and 0.2 radian
angle setting. Total counts cover the closed solid. Roof counts cover
just the rational face. The Rust scorer projects 28 points per roof
triangle onto the same reloaded spline for both meshes. A triangular
lattice of sixths includes vertices, edge midpoints and the centroid.
Gap is the maximum sampled distance. Turn is the largest angle between
the projected surface normals at the ends of a triangle edge. These
diagnostics describe the last mesh and run outside the timer. They
sample the achieved accuracy, with no guarantee of finding the true
maximum. OCCT's controls have their own semantics.

| Spans | Request mm | Kernel | Total | Roof | Gap mm | Turn rad | Mesh ms |
|---:|---:|---|---:|---:|---:|---:|---:|
| 16 | 0.5 | OK | 3034 | 2988 | 0.449777 | 0.17270 | 2.749 (2.707–2.812) |
| 16 | 0.5 | OCCT | 3884 | 3874 | 0.672103 | 0.43995 | 22.463 (20.203–24.568) |
| 16 | 0.25 | OK | 6120 | 6074 | 0.225028 | 0.17270 | 6.222 (6.136–6.401) |
| 16 | 0.25 | OCCT | 6662 | 6652 | 0.331159 | 0.37724 | 36.963 (36.921–38.645) |
| 48 | 0.5 | OK | 3050 | 3004 | 0.450203 | 0.17668 | 2.987 (2.898–3.330) |
| 48 | 0.5 | OCCT | 4126 | 4116 | 0.498471 | 0.38697 | 34.449 (32.477–35.415) |
| 48 | 0.25 | OK | 6144 | 6098 | 0.224901 | 0.17668 | 6.053 (5.995–6.606) |
| 48 | 0.25 | OCCT | 7846 | 7836 | 0.440988 | 0.45972 | 61.749 (61.046–64.203) |

On the 48-span roof at 0.5 mm the original mesh had 7,460 triangles
across the solid and a maximum endpoint turn of 0.415 rad. A straight
rim with identical endpoint normals hid the turn between them. The
mesher now probes along straight spline edges. On full smooth patches
with four straight boundaries it seeds for axial bend and refines for
local twist and interior error. The other patch layouts retain the
previous grid rule.

### Memory at tighter panel tolerances

Pass multiple release executables to `panel_memory.py` for a paired
run. It alternates their order and checks identical STEP hashes.
The baseline used the same driver with the original faceter. Each
peak covers panel generation, exchange, six meshes (one live at a
time) and the final accuracy check. Values are median peak resident
MiB of three fresh processes per binary on macOS, four Rayon workers.

| 48 spans | Original triangles | Current triangles | Original MiB | Current MiB |
|---|---:|---:|---:|---:|
| 0.1 mm | 34,238 | 15,440 | 25.7 | 15.0 |
| 0.05 mm | 67,608 | 30,862 | 41.2 | 20.0 |

The tighter meshes reached sampled gaps of 0.090055 mm and
0.045002 mm respectively, with maximum endpoint turn 0.17668 rad
for both. Additional 4, 8, 32 and 64 span checks at 0.5 and 0.25 mm
stayed below the requested gap and angle.

## Mounting bracket and shelled housings

- The L bracket is a 90 × 60 mm section in 8 mm stock, 50 mm wide.
  Round six extrusion edges at R3, including the inside root. Drill
  four 7 mm holes through the foot and two through the upright.
- Start both housings from the same 120 × 80 × 30 mm blank with R6
  vertical corners. Remove the lid and shell inward 2 mm. Join four
  10 mm diameter screw bosses, drill 3.2 mm through each boss and
  the floor and cut an 8 mm side port. The vented version adds an
  8 × 4 array of 4 mm holes through the base.

Build starts with reloaded AP214 stock and tools, with feature selection
outside the timer. Both kernels apply the same ordered features. The
resulting solids are checked for validity and compared by volume, area
and centroid. The generator checks volume against the dimensions
independently. Read and cold mesh use the same AP214 result from
OpenKernel. The readers must agree on face count. Mesh requests are
0.05 mm and 0.2 radians with a 1% volume check. All timing tables in these
two sections report local release medians (range) for five samples
after one warm-up. OCCT uses cadquery-ocp-novtk 8.0.1.1.0 with native
parallel meshing. Binding overhead is included. Thread budgets can differ.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| bracket | 20 | build | 4.046 (3.799–4.654) | 25.703 (24.865–28.192) | — |
| bracket | 20 | read | 0.457 (0.406–0.493) | 8.398 (8.297–8.505) | — |
| bracket | 20 | mesh | 0.596 (0.492–0.720) | 5.100 (4.797–5.478) | 1004/1940 |
| housing | 32 | build | 4.827 (4.674–5.096) | 33.111 (32.534–36.067) | — |
| housing | 32 | read | 0.758 (0.722–0.873) | 10.425 (10.165–10.608) | — |
| housing | 32 | mesh | 1.012 (0.899–1.085) | 5.718 (5.618–6.192) | 1456/2828 |
| vented | 64 | build | 40.906 (39.811–41.750) | 217.688 (214.951–220.964) | — |
| vented | 64 | read | 1.452 (1.405–1.607) | 24.771 (24.472–26.152) | — |
| vented | 64 | mesh | 1.904 (1.672–1.954) | 38.656 (36.809–42.514) | 5680/11020 |

### Mechanical peak memory

`--memory 3` takes the median high-water mark from three fresh
processes per cell via `wait4`. Idle loads the executable or the
Python interpreter and its imports. Read adds STEP loading and
property checks. Mesh includes read plus one cold validated mesh.
These process peaks include different runtime costs, notably OCP
and Python for OCCT. Compare growth with workload within each
column. The differences between peaks cannot isolate allocations.

| Case | Child | OK MiB | OCCT MiB |
|---|---|---:|---:|
| bracket | idle | 1.6 | 252.4 |
| bracket | read | 3.1 | 262.1 |
| bracket | mesh | 4.1 | 268.0 |
| housing | idle | 1.6 | 252.2 |
| housing | read | 3.3 | 262.4 |
| housing | mesh | 4.5 | 270.7 |
| vented | idle | 1.6 | 252.1 |
| vented | read | 3.9 | 264.2 |
| vented | mesh | 6.6 | 299.8 |

### Trimmed rational roofs

The panel driver also accepts `crop-16` and `window-48`. Both use
separable rational weights to keep the trim curves on vertical walls.
Crop the support to the middle 90% of each parameter range. The second
case also has a through-opening spanning 32% to 68% of each parameter.
The same STEP, sampling and cold mesh procedure as above gives the
following results. Before local refinement the totals were 4,566 and
8,876 on the crop and 4,208 and 8,032 on the windowed panel.

| Layout and spans | Request mm | Kernel | Total | Roof | Gap mm | Turn rad | Mesh ms |
|---:|---:|---|---:|---:|---:|---:|---:|
| crop-16 | 0.5 | OK | 2426 | 2356 | 0.450315 | 0.08891 | 2.475 (2.330–2.511) |
| crop-16 | 0.5 | OCCT | 2752 | 2692 | 0.732044 | 0.10306 | 17.078 (15.134–17.344) |
| crop-16 | 0.25 | OK | 4768 | 4698 | 0.224852 | 0.08891 | 3.912 (3.752–4.056) |
| crop-16 | 0.25 | OCCT | 4830 | 4748 | 0.367858 | 0.07482 | 36.271 (33.068–42.610) |
| window-48 | 0.5 | OK | 2388 | 2124 | 0.448140 | 0.05391 | 4.208 (3.969–4.404) |
| window-48 | 0.5 | OCCT | 2498 | 2378 | 0.494106 | 0.10688 | 18.246 (16.280–18.650) |
| window-48 | 0.25 | OK | 4406 | 4142 | 0.224572 | 0.03310 | 5.301 (5.263–5.413) |
| window-48 | 0.25 | OCCT | 5322 | 5164 | 0.382777 | 0.07780 | 35.124 (34.975–35.999) |

### Flanged adapter and extruded heat sink

Run `mechanical_perf.py "$bin/mechanical_perf" adapter heatsink --parallel --memory 3`
with the same setup as above. Both cases start with finished stock
and preloaded tools. Timed builds include the ordered Boolean operations.
The generator independently checks the expected volume from the
dimensions. Both readers check topology, mass properties and face count
on the same result bytes.

- A 96 mm diameter flange has a 52 mm pilot, a stepped 32/40 mm
  bore and a 3 mm wide face seal recess. Six counterbored mounting
  holes on a 76 mm bolt circle bring the build to 16 operations.
- A 100 × 70 mm extruded base carries eleven 2 × 25 mm fins on
  7.5 mm centres. Four counterbored rail holes take eight cuts.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| adapter | 30 | build | 8.859 (8.561–8.976) | 47.646 (46.586–53.708) | — |
| adapter | 30 | read | 0.576 (0.524–0.585) | 10.243 (10.170–11.504) | — |
| adapter | 30 | mesh | 1.037 (1.015–1.107) | 9.649 (8.561–11.528) | 2808/4832 |
| heatsink | 62 | build | 6.185 (5.595–6.507) | 63.792 (62.820–69.140) | — |
| heatsink | 62 | read | 1.366 (1.221–1.555) | 21.810 (20.231–22.670) | — |
| heatsink | 62 | mesh | 0.883 (0.723–1.019) | 6.402 (6.062–7.461) | 1228/2220 |

The process measurements below include validation. As above, the OCCT
column includes Python and OCP. The idle row shows the baseline cost.

| Case | Child | OK MiB | OCCT MiB |
|---|---|---:|---:|
| adapter | idle | 1.5 | 252.5 |
| adapter | read | 2.9 | 262.1 |
| adapter | mesh | 4.9 | 273.4 |
| heatsink | idle | 1.5 | 252.4 |
| heatsink | read | 3.7 | 264.1 |
| heatsink | mesh | 4.8 | 276.1 |

### Drafted injection-molded housing and cover

Run `mechanical_perf.py "$bin/mechanical_perf" molded cover --parallel --memory 3`
in the same environment as above. The 120 × 80 mm mating rims have
aligned screw positions. The housing is 30 mm deep with 2 mm walls and
floor. The cover is 9 mm deep with 1.6 mm walls and floor. Each part
opens along its local positive Z axis.

Both kernels start from the same drafted stock and perform 15 Boolean
operations. The first cut leaves a cavity with 1.5° draft on both sides
of each wall. Four longitudinal ribs cross two transverse ribs. The
housing ribs are 1.2 mm thick at their roots and 8 mm high. The cover
ribs are 1 mm thick and 4 mm high. Ribs and bosses narrow at 0.75°.
Each pair of bosses has a blind 2.5 mm pilot in the housing and a
3.6 mm clearance hole through the cover. The independent volume check
integrates the linear section dimensions and counts each of the eight
rib intersections once. This synthetic exercise omits tooling details
such as ejector pads and root fillets.

The local release run uses the same five samples, cold mesh settings
and Python binding as above. Machine load varied substantially during
this run. Use the ranges when comparing timings. Fresh process peaks
include runtime and validation overhead, with three runs per cell.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| molded | 87 | build | 34.892 (28.845–50.325) | 286.218 (277.674–343.139) | — |
| molded | 87 | read | 4.085 (2.513–5.795) | 58.564 (43.858–79.293) | — |
| molded | 87 | mesh | 5.902 (1.260–17.565) | 43.197 (34.896–69.613) | 1276/5084 |
| cover | 83 | build | 25.522 (20.787–72.360) | 234.173 (219.361–284.574) | — |
| cover | 83 | read | 2.509 (2.421–18.708) | 62.612 (47.093–86.372) | — |
| cover | 83 | mesh | 8.742 (1.526–13.299) | 37.964 (26.373–50.594) | 1292/3564 |

| Case | Child | OK MiB | OCCT MiB |
|---|---|---:|---:|
| molded | idle | 1.6 | 252.4 |
| molded | read | 4.3 | 264.8 |
| molded | mesh | 5.2 | 282.0 |
| cover | idle | 1.6 | 252.5 |
| cover | read | 4.2 | 264.5 |
| cover | mesh | 5.3 | 279.6 |

### Fan grille and vacuum fixture · 2026-12-15

Run `mechanical_perf.py "$bin/mechanical_perf" grille vacuum --parallel --memory 3`
with the release binary and four Rayon workers as above. Both cases
also run in the default mechanical suite. Both are original synthetic
parts. Each kernel receives the same AP214 blank and cutting tools.
Rounded stock, rounded cutters and annular cutters are prepared before
timing. Build time covers the ordered cuts.

- The 120 × 120 × 5 mm grille has a rounded perimeter, two staggered
  rings of 12 and 24 radial vents with 2.5 mm corner radii, and four
  recessed fastener seats. The independent volume uses the rounded
  rectangle areas and stepped bore depths for all 44 cuts.
- The 192 × 132 × 16 mm fixture has six stations. Each has an annular
  seal groove around an 18 mm radius recess and five vacuum ports.
  Four counterbored mounts bring the total to 50 cuts. The volume
  calculation deducts only the 15 mm of each port below its recess.

The table gives local medians and ranges over five runs after warmup.
Both meshers were asked for 0.05 mm and 0.2 rad. Closed OpenKernel
meshes and both mesh volume checks passed. OCCT uses its own parallel
thread budget through the offline Python binding. Peak resident memory
in MiB includes the runtime and checks, with three fresh processes per
cell. The idle rows show the cost of loading each runtime.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| grille | 310 | build | 272.844 (259.266–299.034) | 1193.785 (1098.260–1254.084) | — |
| grille | 310 | read | 7.484 (7.381–7.679) | 128.054 (114.411–129.845) | — |
| grille | 310 | mesh | 3.893 (3.734–3.968) | 69.567 (64.870–80.131) | 6508/12236 |
| vacuum | 84 | build | 54.227 (53.056–54.846) | 255.297 (240.905–262.406) | — |
| vacuum | 84 | read | 1.547 (1.522–1.553) | 25.554 (25.377–37.403) | — |
| vacuum | 84 | mesh | 2.409 (2.390–2.550) | 42.788 (39.732–53.811) | 8324/14452 |

| Case | Child | OK MiB | OCCT MiB |
|---|---|---:|---:|
| grille | idle | 1.6 | 252.4 |
| grille | read | 8.7 | 276.5 |
| grille | mesh | 10.8 | 341.5 |
| vacuum | idle | 1.6 | 252.3 |
| vacuum | read | 3.9 | 264.7 |
| vacuum | mesh | 7.3 | 295.0 |

### Forked clevis and keyed coupling · 2026-12-15

Run `mechanical_perf.py "$bin/mechanical_perf" clevis coupling --parallel --memory 3`
with the release build and four Rayon workers. Both cases also run in
the default suite. Each kernel starts with the same AP214 stock and
tools prepared before timing. Build time covers the ordered cuts.

- The clevis starts as a 96 × 48 × 38 mm blank with four 7 mm edge
  rounds. Eight cuts make a 24 mm fork opening, a transverse bore
  with two recessed seats and two counterbored mounts. The volume
  calculation accounts for the rounded corners removed by the slot.
- The 76 mm diameter coupling is 32 mm high. Its 38 cuts form a keyed
  bore, six counterbored holes and 24 scallops. The volume calculation
  integrates the bore overlap inside the key slot and subtracts two
  circular segments per scallop.

Times are medians and ranges from five runs after warmup. The offline
OCCT binding uses its own thread budget. Both meshers received 0.05 mm
and 0.2 rad. Volume checks and OpenKernel mesh closure passed. The
checks do not establish identical pointwise error. Peak RSS is the
median of three fresh processes per cell, including runtime startup
and validation. The idle rows give the baseline for each runtime.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| clevis | 28 | build | 4.380 (3.989–4.430) | 27.393 (24.912–29.464) | — |
| clevis | 28 | read | 0.573 (0.540–0.615) | 9.035 (8.895–9.423) | — |
| clevis | 28 | mesh | 0.691 (0.600–0.871) | 3.993 (3.638–4.251) | 1268/2444 |
| coupling | 72 | build | 38.896 (38.508–40.224) | 269.034 (254.830–279.053) | — |
| coupling | 72 | read | 1.817 (1.743–1.824) | 27.742 (27.434–28.515) | — |
| coupling | 72 | mesh | 1.179 (1.136–1.285) | 21.309 (20.059–22.198) | 3424/6552 |

| Case | Child | OK MiB | OCCT MiB |
|---|---|---:|---:|
| clevis | idle | 1.6 | 252.4 |
| clevis | read | 3.1 | 262.4 |
| clevis | mesh | 4.4 | 270.8 |
| coupling | idle | 1.6 | 252.0 |
| coupling | read | 4.0 | 264.6 |
| coupling | mesh | 6.2 | 288.9 |

### Manifold, curved impeller and pin-fin cooler · 2026-12-15

Run `mechanical_perf.py "$bin/mechanical_perf" manifold impeller pins --parallel --memory 3`
with the release build and four Rayon workers. The offline OCCT binding
uses its own parallel mesh settings. These three synthetic parts are
also in the default suite. Both kernels start from the same AP214
stock and tools. Only the ordered Boolean operations are timed for
build. Read and mesh use the same completed STEP part in both kernels.

- **Manifold** — 27 cuts in 160 × 56 × 28 mm stock. Six transverse
  bores cross one longitudinal bore. The volume check adds back
  `16r³/3` for each perpendicular intersection of equal 3.5 mm radius
  bores. There are twelve recessed ports and four recessed mounts.
- **Impeller** — 15 operations on a 104 mm diameter disk. A stepped
  shaft bore passes through a raised hub. Twelve curved vanes follow
  0.9 rad arcs around offset centres. Each adds an annular sector
  12 mm high above the disk.
- **Pins** — 84 operations. Seventy-two staggered pins overlap the
  110 × 80 × 6 mm base by 1 mm each. The volume check counts the
  exposed 18 mm per pin and deducts six stepped mounting holes.

The timings are medians and ranges of five runs after warmup. Both
meshers received 0.05 mm and 0.2 rad. Both volume checks and OpenKernel
mesh closure passed. The triangle counts describe those settings and
do not establish the same pointwise error. The RSS table gives median
peak MiB over three fresh processes including runtime loading, read
and validation as applicable. Idle rows show the runtime cost.

| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |
|---|---:|---|---:|---:|---:|
| manifold | 61 | build | 25.818 (24.802–29.230) | 255.871 (223.955–455.713) | — |
| manifold | 61 | read | 1.495 (1.466–1.735) | 31.893 (29.963–55.476) | — |
| manifold | 61 | mesh | 2.096 (2.021–2.358) | 13.676 (11.152–16.058) | 4616/8732 |
| impeller | 68 | build | 15.353 (14.991–17.343) | 74.087 (72.185–82.732) | — |
| impeller | 68 | read | 1.725 (1.665–1.903) | 20.169 (19.888–20.705) | — |
| impeller | 68 | mesh | 1.045 (0.879–1.216) | 7.357 (6.978–7.584) | 1656/2412 |
| pins | 168 | build | 102.753 (101.953–118.489) | 585.685 (573.038–734.345) | — |
| pins | 168 | read | 2.282 (2.189–2.290) | 39.047 (38.229–40.498) | — |
| pins | 168 | mesh | 3.096 (2.915–3.185) | 162.616 (142.780–164.927) | 10788/21204 |

| Case | Child | OK MiB | OCCT MiB |
|---|---|---:|---:|
| manifold | idle | 1.6 | 252.4 |
| manifold | read | 3.5 | 264.5 |
| manifold | mesh | 5.8 | 283.9 |
| impeller | idle | 1.6 | 252.2 |
| impeller | read | 3.9 | 264.1 |
| impeller | mesh | 5.4 | 274.5 |
| pins | idle | 1.6 | 252.2 |
| pins | read | 4.7 | 266.7 |
| pins | mesh | 8.8 | 321.4 |

## Randomized Booleans and blends · 2026-12-15

The offline differential runner cycles through eight synthetic families.
Each case uses its own random stream keyed by seed and index. Both kernels
build the part independently from dimensions in millimetres. The families
cover a bore breaking through a side, a bored boss, intersection and union
of rotated blocks, crossing bores, a fully rounded box, a drilled plate
with four vertical rounds and a cylinder with both rims rounded.

```sh
cargo build --locked --release -p openkernel-bench --example part_fuzz
exe="${CARGO_TARGET_DIR:-target}/release/examples/part_fuzz"
uv run --offline --no-project --with cadquery-ocp-novtk==8.0.1.1.0 python -B onshape-referee/part_fuzz.py "$exe" --seed 777 --count 256
uv run --offline --no-project --with cadquery-ocp-novtk==8.0.1.1.0 python -B onshape-referee/part_fuzz.py "$exe" --seed 777 --stress --count 80
```

The runner writes one JSON record per disagreement and a final tally.
Any disagreement makes the exit status nonzero. Replay a single index
with `--start 18 --count 1`, keeping the same seed and stress setting.
Stress mode draws a gap log-uniformly from 0.0001 to 0.01 mm, using
gap divided by width in radians for the rotated blocks.

Require a single valid solid in both kernels. Compare volume and surface
area in SI units to 1e-7 relative or 1e-13 absolute and the centre of
mass to 1e-8 m Euclidean distance. OpenKernel also checks mesh closure
and agreement of signed mesh volume to within 1% at a chord tolerance
of 0.001 times the blank height and a turn limit of 0.16 rad. For
intersection disagreements, clip the horizontal rectangles independently
and extrude their overlap to check all five numbers.

Seed 777 at 99bd8bb with the new runner and cadquery-ocp-novtk 8.0.1.1.0
matched on all 256 ordinary cases. The same 80 stress cases improved
from 59 to 79 matches. All 18 failed rounds and both failed thin
bosses now matched. All 336 OpenKernel results passed the validity,
closure and mesh volume checks.

The stress command still returns 1 for case 18. The boxes differ in
angle by 4.203 microradians. OCCT and OpenKernel report centres 21.6 nm
apart and a relative area difference of 1.51e-7. The independent
polygon calculation agrees with OpenKernel to within 1e-16 m in centre
and 1e-14 relative in both volume and area. The runner leaves the
disagreement visible and prints all three results.

### Multi-seed comparison · 2026-12-15

The default `classic` suite retains the original index mapping. The
`extended` suite adds eight more families. Repeat `--seed` to run more
streams. To replay a failure, keep the suite and stress setting and pass
the single seed with `--start INDEX --count 1`. All checks and tolerances
above apply to both suites. Each run prints a separate tally per seed.

| Extended family | OpenKernel operation | Independent OCCT construction |
| --- | --- | --- |
| tray, cup | Hollow through the top of a box or cylinder | Subtract a box or cylinder with the specified wall and floor thickness |
| bevel, hub | Chamfer four parallel edges or both circular rims | Select vertical edges or circles and chamfer at the same setback |
| barrel, slice | Revolve a weighted quadratic profile, optionally intersect with a block at half height | Revolve a closed planar section containing a rational Bézier and apply the same cut |
| lobed, pierced | Loft a periodic cubic between two heights, optionally drill an eccentric bore | Convert each uniform span to its four Bézier controls, extrude the closed wire and apply the bore |

Shell and chamfer stress cases leave 0.0001–0.01 mm before the limiting
setback or cavity collapse. Revolved profiles vary the middle weight
logarithmically from 10^−0.8 to 10^0.8. The last pair increases the
three-lobed modulation to 32–52% of the control polygon radius.
The independent clipping check now covers unions too. For transverse
blocks, subtract the intersection volume, first moments and area from
the corresponding sums for the two boxes.

```sh
cargo build --locked --release -p openkernel-bench --example part_fuzz
exe="${CARGO_TARGET_DIR:-target}/release/examples/part_fuzz"
overall=0
for suite in classic extended; do
    for mode in ordinary stress; do
        flag=""
        if [ "$mode" = stress ]; then flag="--stress"; fi
        uv run --offline --no-project --with cadquery-ocp-novtk==8.0.1.1.0 python -B \
            onshape-referee/part_fuzz.py "$exe" --suite "$suite" \
            --seed 1 --seed 42 --seed 777 --seed 2026 --seed 9001 --count 160 $flag || overall=1
    done
done
test "$overall" -eq 0
```

With kernel revision e421422, seed 9001 stress case 114 now passes.
Across all five streams, the extended suite matched 800/800 ordinary
and 800/800 stress cases. The classic suite matched 800/800 ordinary
and 777/800 stress cases. All 3,200 OpenKernel solids passed validity,
mesh closure and mesh volume checks.
The remaining 18 intersections and five unions are nearly parallel
boxes. For all 23, the largest differences from independent clipping
were as follows.

| Kernel | Relative volume | Relative area | Centre distance (m) |
| --- | ---: | ---: | ---: |
| OpenKernel | 6.67e-16 | 6.67e-16 | 1.77e-17 |
| OCCT | 2.04e-7 | 8.46e-7 | 1.10e-7 |

The stress comparison retains its nonzero exit for these disagreements.

## Assembly and body exchange fuzzing

Add `--exchange` to replay a part through XT and STEP. Keep the same seed,
suite, stress setting and index to reproduce a failure. For example, this
runs one case with the parallel readers enabled.

```sh
cargo build --locked --release -p openkernel-bench --features rayon --example part_fuzz
exe="${CARGO_TARGET_DIR:-target}/release/examples/part_fuzz"
RAYON_NUM_THREADS=4 uv run --offline --no-project --with cadquery-ocp-novtk==8.0.1.1.0 \
    python -B onshape-referee/part_fuzz.py "$exe" --exchange --suite extended \
    --stress --seed 777 --start 7 --count 1
```

The part generator stays on its original random stream. A second stream
keyed by seed and index selects AP203, AP214 or AP242, the depth, local
placements and multipart order. Reusing layouts across the four combinations
of suite and stress mode isolates the effect of changing the geometry.

- Read a single body in each format, check topology, compare mass properties
  and require a closed mesh. Compare native XT entities by ID as well.
- Rotate the root order of three or 67 bodies. The large files must exceed
  128 KiB in both formats to exercise parallel decoding with four threads.
- Read and rewrite a shared assembly twice. Check references, local frame
  images of the origin and three unit vectors, and XT transform IDs.
  XT includes reflections and uniform scales. STEP uses rigid placements.
- Use local OCCT to read the second STEP generation. Visit every solid
  occurrence, including repeated placements. Match the unordered collection
  against original volumes, areas and world centres using the same tolerances
  as the construction tests. This checks transfer of a generated shape.
  The earlier independent Boolean comparisons remain separate.

With the five seeds above and indices 0–63, all 1,280 cases passed
with four Rayon threads. There were 320 layout seeds, each used four
times. OCCT matched all 8,004 solid occurrences. The set included
392 AP203, 484 AP214 and 404 AP242 cases. In 172 cases the multipart
check included 67 bodies per file. These figures measure internal XT
round trips and independent STEP readback. Vendor XT interoperability
is outside this run.

## Machined parts and near-limit cuts

The `machined` suite adds eight families. OpenKernel groups repeated
tools with `boolean_many`. The local OCCT binary applies the cuts in
sequence. Each stress case draws a length between 0.0001 and 0.01 mm
on a logarithmic scale.

| Family | Construction | Stress length |
| --- | --- | --- |
| counterbore | Two drills with larger coaxial recesses | Remaining floor thickness |
| countersink | Two through holes with conical mouths | Remaining length of cylindrical bore |
| flange | Six holes around a central bore | Web between bore and bolt holes |
| overlap | Two intersecting through holes rotated in plan | Half the overlap along the centre line |
| socket | Off-centre blind pocket with four rounded corners | Half the shortest straight segment |
| reducer | Axially drilled frustum | Wall thickness at the narrow end |
| slant | Inclined drill through a plate | Clearance from the elliptical opening to the side |
| dish | Hemispherical pocket | Stock left below the pole |

For countersinks, OpenKernel extends the cone beyond both ends of the
cut and unites it with the drill. OCCT removes just the frustum between
the drill radius and the mouth after drilling. The independently checked
tool volume is the drill volume plus π times the flared height times
(R − r)(R + 2r)/3, where R and r are the tool's maximum and drill radii.

```sh
cargo build --locked --release -p openkernel-bench --features rayon --example part_fuzz
exe="${CARGO_TARGET_DIR:-target}/release/examples/part_fuzz"
overall=0
for stress in "" "--stress"; do
    for exchange in "" "--exchange"; do
        RAYON_NUM_THREADS=4 uv run --offline --no-project --with cadquery-ocp-novtk==8.0.1.1.0 \
            python -B onshape-referee/part_fuzz.py "$exe" --suite machined \
            --count 128 --seed 1 --seed 42 --seed 777 --seed 2026 --seed 9001 \
            $stress $exchange || overall=1
    done
done
test "$overall" -eq 0
```

The initial 384 construction checks found 26 invalid countersink tools.
A classifier could sample past the tip of the cone. After the domain
check, all 640 ordinary and 640 stress constructions matched. All 1,280
corresponding exchange checks passed. Each exchange case uses internal
XT and STEP round trips and local OCCT readback of the STEP assembly.
The construction and exchange modes reuse the same part dimensions.

As a separate check after the spline work, seeds 31415 and 65537
at indices 0–47 passed all 288 ordinary constructions and all 288
exchange cases across `classic`, `extended` and `machined`. This run
used new layout seeds. The 23 historical near-parallel stress
disagreements are outside these results.

### Fabrication families

Use the machined commands above with `--suite production --count 60`
and the same five seeds. Indices cycle through the families in table
order. Each row has four consecutive indices. To replay the first
failure from the initial run use `--suite production --stress --seed 777
--start 0 --count 1`.

| Stock | Families | Stress variations |
| --- | --- | --- |
| Machined | Keyed sleeve, seal groove flange, T-slot rail, scalloped jaws | Thin corner ligaments and floors, exact cylinder contact, shallow cuts and near misses |
| Sheet metal | Angle, U-channel, Z-clip, vent panel | Punched holes near bend tangents, thin webs between obround slots |
| Molded | Drafted cap, twin hollow bosses, ribbed tray, snap latch | Small taper, thin boss lips, nearly flush ribs and a hole near the free end |

Stress clearances and taper increments span 0.1–10 μm. The sheet
profiles have circular bends of constant thickness. The cases test
final geometry and exchange, without forming simulation or mold
release analysis. OCCT builds the same dimensions independently,
including a pocketed blank for the ribbed tray, three cuts per
obround slot and three-point arcs for the bent sections.

Seed 777 first exposed two keyways whose corner ligaments disappeared
under the faceted outer rim. After the shared rim repair, all 300
ordinary and 300 stress constructions matched OCCT. The same 600 parts
passed the exchange checks, including local OCCT readback of the STEP
assemblies. These totals count each pair of modes separately.

### Paired jaw contacts

Run the same five seeds with `--suite contact --count 60`. Each triplet
uses one jaw blank, two mounting holes and two opposed cylindrical
cutters. Only the cutter offset changes between a miss, a touch and
a cut. The ordinary offset is 25–80% of the cutter radius. Stress
offsets range from about 32 nm to 10 μm. The touch is intentionally
repeated across modes.

Both kernels now have to agree independently with the jaw's analytic
volume and surface area within 2 × 10⁻¹² relative error during construction.
This applies to jaws in both suites. The exchange checks keep the same
tolerances as the other families. Across 100 stress triplets the smallest
cut removed 3.71 × 10⁻¹⁰ of the part volume. Substituting exact contact
for a real cut would pass the ordinary bulk comparison in 55 of 100
cases. The analytic volume check distinguishes all 100.

Reproduce the sensitivity check in the same offline OCP environment
from `onshape-referee/`.

```python
from math import isclose
from part_fuzz import agrees, generate, production

missed = 0
for seed in (1, 42, 777, 2026, 9001):
    for i in range(0, 60, 3):
        a, b, c = [production.jaw_properties(generate(seed, i+j, True, "contact")[1])
                   for j in range(3)]
        assert a == b and c[0] < b[0] and not isclose(c[0], b[0], rel_tol=2e-12)
        # The same centroid follows from symmetry.
        missed += agrees(b + [0.]*3, c + [0.]*3)
assert missed == 55
```

All 600 contact constructions passed both the analytic check and
the kernel comparison. All 600 associated exchange checks passed.

### Narrow walls between curves

Use `--suite clearance --count 64` in the five-seed machined loop above.
Displace the smaller feature toward the circular or semicircular rim at
a randomized angle. Ordinary gaps are 4–16% of the local outside radius.
Stress gaps are 0.1–10 μm. Each seed repeats these eight cases in order.

| Index modulo 8 | Family | Feature near the rim |
| --- | --- | --- |
| 0 | Eccentric bushing | Through bore |
| 1 | Mitered sleeve | Elliptical opening in the slanted end |
| 2 | Register plate | Off-center bore on a recessed shoulder |
| 3 | Sheet gasket | Four ports around a central opening |
| 4 | Stamped link | Two holes in semicircular ends |
| 5 | Tapered nozzle | Bore near the small end |
| 6 | Molded standpipe | Bore near the drafted boss lip |
| 7 | Molded button | Pin beside the drafted cavity wall |

The initial 320 stress constructions had 38 failures. The Boolean and
validation paths could put a sample on the wrong side of a neighboring
curve when coarse chords crossed. Counting the distance to the neighboring
outline when selecting the sample eliminated those failures. The broader
stress sweep through index 95 also passed all 480 construction checks.
These runs overlap.

To replay the separate STEP discrepancy use `--suite clearance --seed 777
--start 1 --count 1 --exchange`. The first mitered tube matched OCCT
directly. On imported STEP the volume differed by about six parts per
million. The writer now includes a cylinder parameter curve for compatible
full ellipses. The 3D ellipse stays authoritative. The external comparison
uses the original tolerances.

All 320 ordinary and 320 stress constructions passed on the final
implementation. All 640 corresponding XT and STEP exchange checks
passed, including OCCT readback of the STEP assemblies.

The additional stress cases at `--start 64 --count 32` passed both modes,
bringing the five-seed totals to 800 construction and 800 exchange checks
for the new families. On seeds 31415 and 65537, indices 0–23 across
`classic`, `extended`, `machined`, `production` and `contact` passed 240
ordinary construction checks and the corresponding 240 exchange checks.

### Oblique cuts and tapered walls

Use `--suite oblique --count 64` in the five-seed machined loop above.
Dimensions are in millimeters. Ordinary cases choose a gap of 2.5–7.5%
of the smaller stock dimension. Stress cases choose 0.1–10 μm on a
logarithmic scale. These gaps are measured along the indicated axis.

| Index modulo 8 | Family | Controlled gap |
| --- | --- | --- |
| 0 | Solid wedge shim | Minimum vertical distance between two sloping ends |
| 1 | Annular seat | Same gap with a central bore |
| 2 | Machined riser | Horizontal wall between drill and stock edge |
| 3 | Drained pedestal | Minimum boss height above plate |
| 4 | Splayed drill pair | Web between elliptical openings at the base |
| 5 | Perforated sheet | Web along a row of four angled drills |
| 6 | Tapered hood | Height of cutting plane above the low rim at its nearest point |
| 7 | Bored funnel | Same gap with an axial through bore |

The construction check compares volume, area and center of mass for
OpenKernel, OCCT and a third result from the dimensions alone. The
formulas integrate the linear end heights over disks and rectangles,
translate elliptical drill sections with height, and subtract two cones
with the same apex for the tapered parts. Each kernel must agree with
the formulas and with the other kernel. Relative volume and area
tolerance is 1e-7, absolute tolerance 1e-13 in SI units. Centers must be
within 1e-8 m.

Two failures have short replays with `--suite oblique --seed 777`.

- `--stress --start 22 --count 1` exposed an incomplete search at a
  corner of the enclosing triangle during tessellation. Both directions
  around the corner now participate in the edge lookup.
- `--start 6 --count 2 --exchange` matched at construction but drifted
  on external STEP readback. Both solids now carry a parameter curve
  for their complete elliptical rim on the cone. The STEP master stays
  an exact ellipse.

All 640 construction cases (320 ordinary and 320 stress) passed both
the independent formulas and the differential checks. All 640 exchange
cases passed, including the external STEP assembly readback. The initial
diagnostic replays overlap these cases and are excluded from the totals.

For regressions, seeds 31415 and 65537 at indices 0–23 across `classic`,
`extended`, `machined`, `production`, `contact` and `clearance` passed all
288 ordinary construction checks and all 288 exchange checks.

The follow-up at `--start 64 --count 32` passed all four modes with
the same five seeds. Together indices 0–95 cover 960 oblique parts,
480 in each gap range. All 960 construction comparisons and all 960
exchange checks passed, including 120 of each per family.

### Spherical stock and ball-ended tools

Use `--suite spherical --count 64` in the five-seed machined loop.
For the first five parts, a circular rim approaches the sphere's
original north pole. Vary the azimuth and move the plane of that rim
to either side of the pole by 4–12% of the radius in ordinary cases.
The last three parts vary a physical clearance by 2.5–5.5% of the
smaller stock dimension. Stress runs use 0.1–10 μm for both distances.

| Index modulo 8 | Family | Feature |
| --- | --- | --- |
| 0 | Crown | Spherical cap above an inclined plane |
| 1 | Bearing race | Band between two parallel cuts |
| 2 | Lamp shade | Hollow band with two annular ends |
| 3 | Optical lens | Overlap of unequal balls |
| 4 | Scalloped seat | Concave spherical cut in a ball |
| 5 | Dimpled plate | Material left below a ball-ended pocket |
| 6 | Coined disk | Four depressions close to the rim |
| 7 | Ball stud | Circular attachment close to the edge of a plate |

A pole is a feature of the coordinate system. Moving a trim through it
should leave the topology unchanged. For independent controls OCCT uses
latitude-bounded spheres for the crown, race and shade. OpenKernel cuts
the original sphere with a rectangular slab. A separate calculation
integrates disk sections, surface zones and first moments. For each
lens or seat it splits the volume at the plane of the common circle.

To reproduce the initial failures, use `--seed 777 --start 0 --count 16`.
Seven stress cases failed construction. Even at ordinary offsets, all
four race and shade instances disagreed on external STEP readback.
Rims now define latitude frames when they are complete parallel circles.
An additional import test puts the rim exactly through the original pole
and 0.2 μm to either side, retaining the original XT sphere axes.

All 640 construction checks passed at indices 0–63 on seeds 1, 42, 777,
2026 and 9001, half ordinary and half stress. Both kernels agreed with
the analytic volume, area and centroid. The 640 corresponding XT and
STEP exchange checks passed, including external STEP assembly readback.

Extending the same five seeds through index 95 brought the spherical
total to 960 builds and 960 assembly exchanges, all passing. The
`opposed` suite starts with a ball with one flat and adds a tilted flat,
a concave seat or a second ball. In the first six cases on seed 777,
all stress builds failed and all ordinary STEP comparisons failed.
With a common frame and tilted circle traces, indices 0–14 on the
same five seeds in both modes passed all 150 builds and 150 exchanges.
Seven earlier suites also passed 336 builds and 336 exchanges at
indices 0–23 on seeds 31415 and 65537 in ordinary mode.
