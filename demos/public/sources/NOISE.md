# Native measurement drift and compatible Boolean results · 2026-12-15

See the [subsequent offline replay](OFFLINE.md) for the seal and vertex changes.

On **197 previously unseen inputs**, compatibility mode passed **150 strict
checks (76.1%)** and **182 calibrated checks (92.4%)**. Each pass requires
agreement on solid count, face count, volume, area and centroid. Six
models showed a separate sampled boundary discrepancy over 10 nm. Requiring
both the mass/count score and sampled boundary agreement leaves 145 strict
passes and 177 calibrated passes.

[Raw holdout](onshape-referee/noise-holdout.jsonl) ·
[Scorer](onshape-referee/noise.py) ·
[Per-case replay of the 21 earlier misses](onshape-referee/noise-replay.csv)

## Frozen calibration

We used the four [previous sweeps](PRECISION.md), deduplicated by generator
and full-precision arguments, for 524 pairs. For each pair Onshape measured
the same completed solid in its original frame and after a 10× scale and
0.87 radian rotation around (1,2,3). Divide volume by 1,000 and area by 100,
and apply the inverse transform to the centroid. The statistic for each
quantity is the 520th smallest drift, counting from one, from
`ceil((524 + 1) × 0.99)`. Each calibrated limit is the larger of its
statistic and the strict limit. No OpenKernel results, family labels or
fresh measurements enter the estimate.

| Observable | Strict | Native drift statistic | Calibrated |
|---|---:|---:|---:|
| Solid and face counts | Equal | No relaxation | Equal |
| Relative volume | 1e−7 | 1.69092669e−7 | 1.69092669e−7 |
| Relative area | 1e−7 | 1.53126076e−10 | 1e−7 |
| Centroid distance | 10 nm | 174.01237 nm | 174.01237 nm |

Relative differences divide by the larger magnitude. Volume and area also
retain their original absolute allowance of 1e−13 in SI units. The transform check re-queries the face count and carries over the
original solid count. Both counts are measured independently in the
OpenKernel comparison. The native centroid is approximate. The paired experiment captures dependence on scale
and orientation, including any effect of transforming a tolerant body.
The per-observable quantiles give no joint coverage guarantee. They do
not change any geometry tolerance. On the fresh inputs Onshape agreed
with its own transformed results **172/197 strict and 191/197 calibrated**.
Of the 32 additional OpenKernel passes, 27 needed the centroid allowance
alone, two needed volume alone and three needed both.

## Fresh holdout

The complete seed 32452843 passed 98/131 strict and 123/131 calibrated.
The even positions of seed 49979687 passed 52/66 and 59/66. Input order
and both interleaved halves were prepared before scoring. The 65 odd
positions of the second seed have no response and are excluded throughout.
The complete seed covers nine suites, all 63 generators and both settings,
with the repeated tangent jaw removed. These seeds are now development data.

| Suite | N | Exact strict | Exact calibrated | Compat strict | Compat calibrated | Boundary misses |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 24 | 20 | 20 | 23 | 23 | 3 |
| Clearance | 24 | 20 | 22 | 20 | 22 | 0 |
| Contact | 8 | 8 | 8 | 8 | 8 | 0 |
| Extended | 24 | 14 | 23 | 14 | 23 | 0 |
| Machined | 24 | 21 | 22 | 21 | 22 | 0 |
| Oblique | 24 | 10 | 19 | 10 | 19 | 0 |
| Opposed | 9 | 7 | 9 | 7 | 9 | 0 |
| Production | 36 | 31 | 31 | 35 | 35 | 3 |
| Spherical | 24 | 12 | 21 | 12 | 21 | 0 |
| **Total** | **197** | **143** | **175** | **150** | **182** | **6** |

Compatibility matched both counts in 196 cases. One annular cut left a
single native solid with an 8.94 µm floor. The compatibility policy opened
the floor and split the part in two. Exact mode preserved it. A previous
8.05 µm floor opened in Onshape. We have insufficient evidence to pick a
new cutoff. Of the other 14 calibrated misses, 11 agree with independent
[section integrals](onshape-referee/sections.py) at strict precision and
show no sampled discrepancy. Two counterbores and one drilled post remain
unexplained. All 15 count as failures.

The separate boundary check sent 3,136 stratified points, up to 16 per
body rounded to 0.1 nm, to the native bounded faces. It checked 10,447
points in reverse, using native vertices and three samples per edge.
These finite tests can miss localized changes. Five strict passes
(two intersections, two ribs and one union) exceeded 10 nm in at least
one direction. The sixth discrepancy was the seal. The archive retains
these first measurements even after later query changes.

A later fix made stored tolerant vertices explicit candidates in nearest
point queries. All three regenerated request hashes matched the cache.
Replaying the same native points cleared the union discrepancy, leaving
five sampled misses. The strict and calibrated results did not change.
This replay is a diagnostic on known inputs.

## What changed on the 21 earlier misses

Compatibility mode now preserves the actual rib height, slot end circles
and rotated pad planes. At a joint, the two incident faces can retain
different trimming curves. Circular cuts can preserve the rim of a cap
and the trace on the cylindrical wall independently. The existing Boolean
mode remains exact by default. The mass and query improvements also apply
to qualifying tolerant bodies regardless of how they were created.

For tolerant solids bounded by planes and cylinders, integrals use a
body-relative origin and radial flux. Adjacent straight trims meet on
their own plane when the intersection is within vertex tolerance.
Each complete circular joint can contribute its own face radius.
The nearest point query considers secondary line and circle trims
as well as the stored vertex.

| Earlier group | Cases | Now strict | Now calibrated | Original reverse misses before → after | New edge misses before → after |
|---|---:|---:|---:|---:|---:|
| Ribs | 4 | 4 | 4 | 0 → 4 | 0 → 0 |
| Vents | 3 | 3 | 3 | 3 → 1 | 3 → 0 |
| Rotated unions | 2 | 2 | 2 | 2 → 0 | 2 → 0 |
| Counterbores | 4 | 0 | 0 | 4 → 0 | 4 → 0 |
| Seals | 4 | 0 | 0 | 4 → 0 | 4 → 0 |
| Drilled posts | 4 | 0 | 0 | 0 → 0 | 0 → 0 |
| **Total** | **21** | **9** | **9** | **13 → 5** | **13 → 0** |

The first five groups are the 17 previously flagged boundary cases.
The four drilled posts were unresolved. All 21 previously failed strict checks. The two rotated unions already
passed the calibrated checks before these changes. The table compares
the same native points against the old and new local bodies.

* The [original 1,898 points](onshape-referee/noise-points.jsonl)
  include vertices and three interior samples per edge. Four ribs
  originally failed only in the opposite direction. Their new reverse
  residuals reach 3.67 µm because some native vertices sit between
  the face traces. The outstanding vent vertex is 0.47 µm away.
  We did not remeasure the old local-to-native direction.
* The [new 2,670 points](onshape-referee/noise-detail.jsonl) use five
  parameters per edge, including both ends. In a tolerant model the
  end of a trim and the stored vertex can differ. Edge-only agreement
  cannot establish boundary equivalence.

### Why 12 still fail

Each of the four post cuts retains a larger top rim and a smaller drill
diameter through the stock. In the four plain drill controls, both rims
have the drill radius. The controls agree with analytic cap, cylinder
and volume calculations. For the post cuts, even using the original
post radius leaves native top areas 0.034–0.148 mm² below the circular
prediction. A fitted radius would conceal that inconsistency.

On the counterbores and seals, the native cylindrical traces shift at
both ends while the cap planes stay in place. Reproducing this improves
edge agreement but leaves volume and area discrepancies. The
[face-by-face diagnostic](onshape-referee/noise-caps.csv) compares native
face areas with the analytic section. About the midplane, the two cap
area errors contribute height times their sum divided by six to the
volume discrepancy. Each complete wall contributes its signed radius
times its area error divided by three. This accounts for the measured
volume differences to within 4e−9 relative to nominal volume for all
eight cuts. It locates the main discrepancy in the face areas. It does
not determine why those areas differ. No measured area feeds the model.

## Regression checks

| Historical inputs | Strict before → after | Calibrated before → after |
|---|---:|---:|
| Original 660 runs | 476 → 487 | 568 → 578 |
| Previous 32 targeted cases | 21 → 26 | 22 → 26 |
| Original 23 disputed blocks | 23 → 23 | 23 → 23 |
| Previous 524 unique calibration inputs | 368 → 377 | 447 → 454 |

No prior strict or calibrated passes were lost in either mode. The
historical inputs are separate from the fresh score.

## Reproduce offline

From the repository root, the default score reads the frozen first
encounters. Pass `--exe` to compare current measurements. The scorer
suppresses cached boundary results on executable replay because equal
mass properties can hide changed edges.

```sh
python3 -B onshape-referee/noise.py --csv /tmp/ok-fresh.csv
python3 -B onshape-referee/noise_caps.py
python3 -B onshape-referee/noise.py --history training
python3 -B onshape-referee/noise.py --history main --exe "$CARGO_TARGET_DIR/release/examples/part_fuzz"
```

Use the release `part_fuzz` example from `openkernel-bench` with feature
`rayon`. For the [paired replay](onshape-referee/noise_replay.py), supply
the binary from `c556156`, the current binary and a CSV path, in that
order. Fresh measurements follow the [previous archive](PRECISION.md).
Each detail row holds seed, generator, arguments, native SI measures,
faces and edges. Plane descriptors record the horizontal normal
components and signed offset. Cylinder descriptors record horizontal
center and radius. Face areas are in mm². Edge lengths and points are
in mm. The original reverse points are in metres.

## Request ledger

Five attempts against the remaining 88-call approval on one account.
One evaluation returned 21 repeats plus four controls. Three returned
66, 65 and 66 new cases. The last attempt returned HTTP 429. All
successful results were cached. The runner stopped without retries.
The local [rate ledger](REFEREE.md) records zero remaining evaluations
and the retry time. The remaining 83 authorized attempts do not
override the rate hold. All geometry was synthetic.
