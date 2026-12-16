# Offline replay of native measurements · 2026-12-15

These are development results on cached inputs. [First encounters](NOISE.md)
remain unchanged. No new native measurements were made in this round.
Two scores use the same [frozen limits](onshape-referee/noise.py).

* **Analytic** integrates the actual OpenKernel body with `mass_properties`.
  This is also the default measurement in the replay executable.
* **Estimate** uses `BooleanMode::ParasolidCompat.measure(&body)` to approximate
  the public CAD measurement on certain circular joints and inclined sections. The
  reading exposes how many spans use the approximation. It leaves the
  physical mass, inertia, topology and exchange geometry unchanged.
  `BooleanMode::Exact.measure` always gives the analytic values.

| Population | Analytic strict | Analytic calibrated | Estimate strict | Estimate calibrated | Matched counts |
|---|---:|---:|---:|---:|---:|
| [Recent 197](onshape-referee/offline-recent.csv) | 151 | 183 | 151 | 191 | 197 |
| Earlier 1,243 runs | 917 | 1,085 | 931 | 1,151 | 1,243 |
| [21 targeted cases](onshape-referee/offline-targeted.csv), included above | 9 | 9 | 13 | 21 | 21 |

The recent score is **92.9% calibrated on analytic integrals** and **96.95%
on estimated readings**. The latter still misses six inputs. No strict or
calibrated pass was lost on either population. The 1,243 include repeats
from the original sweeps and 23 disputed blocks. The 21 include all 12
circular discrepancies. Those 12 pass volume and area at strict limits
with the estimate, four also pass strict centroid, and all 12 pass the
calibrated test. The analytic integrals still miss the reported values.
These are in-sample results. The estimator needs independent validation.

## Geometry

The measured annular groove with an 8.94 µm floor stays connected.
An absolute cutoff alone disagrees with another measured groove at 9 µm.
For concentric annular cutters the provisional exit band is the smaller
of 9.5 µm and 0.0005 times the inner radius. Cached examples bracket the
absolute transition at 9–9.9 µm and the relative transition at
0.00046–0.00061. These brackets are sparse. A drill can remove a nearly
equal coaxial post by trimming the post flush before making the through
cut. This avoids constructing a vanishing annulus on the tool. The radial
guard lies between the observed removal at 8.15 µm and retention at 9 µm.

For nearly coincident rectangular intersections, three vertices share
the displacement of the incoming and existing corners while the trim
lines stay on their supports. A parallel rib joining the same two walls
uses the previous shared contact height when averaging its new contact.
Ordered through slots share an entry point between the two traces and
average that point with the advancing trace at exit. Unordered rows
have no preferred direction. Vertex tolerances cover both traces.

The [10,447 native points](onshape-referee/offline-points.jsonl) on the
recent inputs all fall within 0.13 nm of the current bounded local
surfaces, edges or vertices. All 1,898 earlier points on the 21 targeted
cases also pass the 10 nm test. The five recent discrepancies were two
intersections, two ribs and the seal. **Only the native-to-local direction
was repeated.** A new local-to-native measurement requires an evaluation
when the rate window permits. In particular the old forward distance for
the seal belongs to the prior split solid.

## Measurement assumptions

The area and length queries in the [detail data](onshape-referee/noise-detail.jsonl)
are inconsistent with integrating the nominal circles. For example, the
two ends of a cylinder can have equal sampled radii but different reported
lengths. We model the resulting measurement bias separately. This is an
empirical approximation to public behavior. No implementation details
of the other kernel are known.

* For a larger coaxial cap imprint over a through bore, the relative
  mismatch on the imprint disk clustered near 197 and 199.8 parts per
  million (ppm). Use their approximate midpoint of 198.5 ppm. After
  accounting for the cap's flux about the midplane, the remaining volume
  difference on the radial gap sweep was approximately 0.004 times radius
  times missing annular area.
* For complete walls with two axially shifted trims, the measured disk
  area differences cluster near 199.8 and 12.2 ppm. The wall area error
  was about −0.14 ppm. The estimate compares the combined axial excursion
  and a radial allowance of 222 ppm of radius with twice the trim offset,
  bounded to 5–10 µm. This provisional transition follows the measured
  change near 22–23 mm at small offsets. The cap facing the displacement
  and the cap left behind can resolve differently. For each cap the
  signed area contributes height times area divided by six to volume.
  First moments use radial flux about the same midplane. Ring-only
  solids now use radial integration even without explicit vertices.
* The transition estimate can fail. In particular the older annular
  groove with the 8.05 µm floor misses by about 25 ppm in area. The
  9 µm groove and counterbore in the separate resolution sweep also
  miss. No fit depends on a case ID, generator, seed or stored result.
  No score changes the native target or the acceptance threshold.

## Inclined end caps

For a cylinder between two planes sloping in the same direction, with
an optional concentric through bore, the reported centroid consistently
moves toward the thin side. The direction persists after rotating and
scaling the part. Use the two cap gradients along the axis of the
cylinder. Let t be the smaller slope, s the difference of slopes,
H the axial thickness at the centre divided by the outer radius R, and
ρ the inner to outer radius ratio. The estimate uses

* lateral drift of (1 + ρ²) t (1 + 12 t²) / H ppm of R toward the thin
  side, and 35% of that distance along the axis toward the shallower cap
* a volume adjustment of −0.20 ppm with an additional −2.6 (ts)² / H ppm
  for solid sections
* an area adjustment of −0.16 ppm for solid sections only. The measured
  sign varies for annuli, so their area is left unchanged.

This is an empirical approximation over a limited range of slopes,
thicknesses and radius ratios. Parallel caps, eccentric bores and mixed
slopes fall back to analytic values. On the development set this adds
34 calibrated passes among the 1,243 earlier rows and five on the recent
197. It adds four strict passes on the earlier rows. The remaining six
recent misses are two mitered sleeves, two shades, a race and a lobed
part. The reported 96.95% is a replay score and cannot establish the
fresh holdout goal.

## Offline reproduction

Build the release `part_fuzz` example in `openkernel-bench` with the
`rayon` feature. From the repository root run

```sh
exe="$CARGO_TARGET_DIR/release/examples/part_fuzz"
python3 -B onshape-referee/offline.py "$exe" --group recent
python3 -B onshape-referee/offline.py "$exe" --group targeted
python3 -B onshape-referee/offline.py "$exe" --group history
```

Use `--csv PATH` for individual results. An empty reverse distance means
the scorer has no archived points for that input. The original numbers
in the CSV are from the archived first measurements, before subsequent
replay fixes.

As a separate pose check on these same 42 inclined sections, all
42 estimates have smaller centroid residuals than the analytic values
against the transformed readings. Using those readings as targets,
39 estimates and three analytic readings pass the calibrated test.
Native original versus transformed passes on 40. Both readings of a
given part remain development data. See [fresh trials](TRIALS.md).

## Mac reproduction · December 15

A release rebuild of `e66d332` on aarch64 macOS reproduces all three
population totals above, including all reverse-distance checks. Recent
estimated misses remain two mitered sleeves, two shades, one race and
one lobed part. This reproduction adds no fresh observations and does
not raise the held-out score. No additional geometry or estimator rules
were introduced. The trial asset check and machine handoff are recorded
in [TRIALS.md](TRIALS.md).
