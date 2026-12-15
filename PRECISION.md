# Native comparison with fresh holdouts · 2026-12-15

See the [follow-up on the 21 discrepancies and fresh calibrated scores](NOISE.md).

Compatibility mode matched all five checks on **372 of 528 fresh runs (70.5%)**.
Exact mode passed 362. Every solid and face count matched in compatibility mode.
The [original 660 cases](PARITY.md) still pass 476 full checks. Their count
matches rose from 650 to 660. No full pass in exact mode was lost.

[Numeric archive](onshape-referee/precision-2026-12-15.jsonl) ·
[Offline scorer](onshape-referee/precision.py) ·
[Web and rib probes](onshape-referee/web-probes.csv)

## What counted

The original checks require equal solid and face counts, relative volume
and area differences at most 1e−7 or absolute differences at most 1e−13
in SI, and centroid distance at most 10 nm. Each reference comes from the
same native construction and operation order. The primary score uses
Onshape's original measurements, including the approximate centroid.
Neither independent controls nor repeated measurements replace a score.

Each full sweep repeats one exactly tangent jaw input in ordinary and
stress mode. Across fresh seeds the score by distinct generator and
arguments is **368/524 (70.2%)**. The original set scores 471/655 that way.
All remaining rows are distinct within those sets. Contact alone changes
from 24/24 to 20/20 on the fresh set and 30/30 to 25/25 on the original.

| Suite | Original compat | Fresh exact | Fresh compat | Fresh V+A | Fresh centroid | Likely measurement misses | Boundary misses | Unresolved |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Classic | 74/80 | 52/64 | 58/64 (90.6%) | 60 | 58 | 0 | 2 | 4 |
| Clearance | 70/80 | 56/64 | 56/64 (87.5%) | 64 | 56 | 8 | 0 | 0 |
| Contact | 30/30 | 24/24 | 24/24 (100%) | 24 | 24 | 0 | 0 | 0 |
| Extended | 46/80 | 36/64 | 36/64 (56.3%) | 55 | 38 | 28 | 0 | 0 |
| Machined | 69/80 | 54/64 | 54/64 (84.4%) | 60 | 55 | 6 | 4 | 0 |
| Oblique | 27/80 | 17/64 | 17/64 (26.6%) | 40 | 18 | 47 | 0 | 0 |
| Opposed | 23/30 | 17/24 | 17/24 (70.8%) | 24 | 17 | 7 | 0 | 0 |
| Production | 105/120 | 81/96 | 85/96 (88.5%) | 85 | 89 | 0 | 11 | 0 |
| Spherical | 32/80 | 25/64 | 25/64 (39.1%) | 40 | 28 | 39 | 0 | 0 |
| **Total** | **476/660** | **362/528** | **372/528** | **452** | **383** | **135** | **17** | **4** |

## First scores on unseen seeds

| Round | Change frozen before scoring | Seeds | Full | Counts |
|---|---|---|---:|---:|
| A | Remove thin webs, imprint flush rib seams | 271828 | 94/132 | 132/132 |
| B | Conserve arc length at the slot ends | 1618033 | 92/132 | 132/132 |
| C | Generalize to evenly spaced rows, reject staggered slots | 8675309, 11235813 | 186/264 | 264/264 |

Each seed covers all nine suites and both settings. No case was selected
by its result. Samples vary in difficulty, so differences between rows
cannot establish a gain. Replaying the final binary on the same 528
inputs still passes 372. One more area check passes on the earlier vent
panel. The previous 32 targeted holdouts pass 21 full checks and all
32 count checks. The historical 23 disputed cases still pass all five
checks. Those two populations are excluded above. Treat all these seeds as
development data in future rounds. Freeze changes and draw new seeds.

## Separating shape and measurement

1. Compare OpenKernel vertices, edge samples and projected face interiors
   to the bounded native faces. In reverse, measure every returned native
   vertex and three samples per edge against the local solid. Use 10 nm as
   the boundary diagnostic threshold. The 528 fresh runs supplied 36,585
   local and 27,275 native samples. The 365 sampled original cases include
   every original miss and all three weak suites.
2. Rotate the existing native body 0.87 radians about (1,2,3) and scale it
   uniformly by ten. Undo the transform on its measured centroid and
   normalize area and volume. All sampled face counts stayed unchanged.
   The recovered centroid shifted over 10 nm on 80 fresh runs and by as
   much as 645 nm. The untransformed result remains the reference.
3. Independently integrate the known solid sections with
   [closed forms and spline quadrature](onshape-referee/sections.py).
   For a measurement diagnosis, require equal counts, both sampled
   distances within 10 nm, and a control passing the original thresholds
   against OpenKernel while missing them against Onshape. These are
   likely measurement differences. Finite samples cannot prove identity.
   A returned zero distance can be limited by the native query resolution.

On the three weak suites **all 114 fresh misses** met these conditions.
Across the 135 likely measurement misses, the largest reverse boundary
distance was below 0.001 nm. The largest control disagreement with
OpenKernel was below 3e−12 relative in volume, 4e−10 relative in area and
2e−14 m in centroid. Of 80 fresh centroid-only misses, 78 met the control
criteria. Two were near-parallel unions with boundary differences.

The 17 fresh misses with boundary differences were four counterbores,
four seal grooves, four ribbed housings, three vent panels and two block
unions. Four drilled posts remain unresolved. On the original sweep,
158 misses meet the measurement criteria, 21 have boundary differences,
and five drilled posts remain unresolved. A five-check pass can also
hide a boundary discrepancy. Four intersections and two unions passed
on fresh seeds despite a sampled gap over 10 nm. Four original unions did
likewise. The scorer flags these separately.

## What changed in the Boolean kernel

- The web transition lay between 7.49 and 7.51 µm across tested straight
  through-slot rows of two to six tools. In compatibility mode only,
  parallel, equally spaced and equally sized slots inside a block can
  form one opening. New arc endpoints meet midway across each web. A
  bisection solves for a circular segment with the original arc length.
  On the five original stress vents the largest relative area error fell
  from 6.18% to below 8.4e−9. Volume still differs by up to 5.65e−5.
- The rib transition lay between 9.9 and 10.1 µm at both tested scales.
  A rib embedded in the floor and both end walls can reach the rim and
  retain its joint outline. This yields 23 faces on the five original
  stress housings. Native supports can retain the lower rib height.
  Making the joint flush trades mass accuracy for the topology. The
  worst original relative area error rose from 2.5e−6 to 9.7e−5 and
  volume error from 2.1e−5 to 4.1e−5. Exact mode retains the step.
- A trial retaining rotated upper pad faces with tolerant seams worsened
  earlier volume and centroid checks. It was discarded. No global
  tolerance, measurement correction or generator-specific rule was added.

## Reproduce offline

Run from the repository root with the part_fuzz release example built.

```sh
python3 -B onshape-referee/precision.py --csv /tmp/frozen.csv
python3 -B onshape-referee/precision.py --exe "$CARGO_TARGET_DIR/release/examples/part_fuzz" --csv /tmp/current.csv
```

Each archive line stores suite, seed, stress flag, index, generator,
arguments, native measurements, exact measurements, compatible measurements,
local sample count and maximum distance, native sample count and maximum
distance, alternate native centroid and normalized transformed measurements.
Measurement vectors hold solids, faces, m³, m² and XYZ in metres. Arguments
use mm and a dimensionless final parameter. Null fields denote unmeasured
controls. Replay drops the frozen boundary diagnosis if local aggregates
change. Recheck the actual boundary before drawing conclusions from a
different binary, even when aggregates agree.

[Witness tooling](onshape-referee/witness.py) regenerates synthetic scripts
offline using the existing generator environment. With a matching binary,
seed and private local response cache, its `--capture` option rebuilds
numeric rows by hashing the full script and measuring the reverse distances.
Only numerical observations are published.

**62 Onshape evaluation attempts** used one account and the existing empty
synthetic studio. All returned HTTP 200. There were 24 initial control
batches, four transition sweeps, two post-change checks and 32 fresh
batches. The last response reported five evaluations remaining. No retries,
uploads, document creation or additional accounts were needed. The prior
33 calls are separate.
