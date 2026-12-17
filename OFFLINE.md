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

## Remaining misses and wider spline limits · December 15

[Independent section checks](onshape-referee/offline-remaining-controls.csv)
cover the six recent estimated misses without changing thresholds or
native readings. Exact volume and area agree with the generating sections
to 2.6e-12 relative or better; centroid distance is below 2.1e-16 m.
The native residuals are approximately 0.09–0.37 ppm in volume,
0.09–0.20 ppm in area and 0.047–0.474 µm in centroid. These measurements
do not justify changing the exact geometry. All six remain failures in
the frozen scoring scheme. Finite section and boundary checks do not
prove complete geometric equivalence.

New offline seed 20261215 covers oblique, spherical and extended at
indices 0–31, ordinary and stress: 192 builds pass local OCCT comparisons.
Indices 0–15 under both settings also pass 96 XT/STEP assembly exchanges
and OCCT reimports. These are development checks, not native holdouts.
Reproduce each suite with `onshape-referee/part_fuzz.py EXE --seed 20261215
--suite SUITE --count 32`, with and without `--stress`; use `--exchange
--count 16` for exchange checks. Raw local logs are under
`.referee/offline-2026-12-15/`.

Beyond the generated ranges, a weighted quadratic revolved wall exposed
excessive tessellation from global parameter-derivative estimates. The
normalized regression with middle weight 100 previously made 348,172
triangles; a weight-10,000 barrel returned `TooFine`. Smooth spline charts
whose initial estimate exceeds 65,536 grid cells now start with at most
64 divisions per parameter and refine locally. Refinement checks still
use the requested chord and normal-angle limits, with a point budget and
an error if the smooth chart has not converged after 24 passes. Creased
charts retain their original seeding.

The meshing regression exercises weights 1, 100 and 10,000, closed meshes,
volume, surface distances at triangle midpoints and centroids, and normal
angles. Each mesh has fewer than 50,000 triangles. This fixes a general
meshing limit; it does not alter analytic mass properties or compatibility
estimates. Reproduce the original barrel with `part_fuzz barrel 100 80 20
22 5 0 10000`. Trial 01 and its staged scripts remain unchanged.

A separate projection regression covers weights 0.0001 through 10,000.
Undamped surface inversion could jump between clamped parameter endpoints
and return the cap instead of a nearby interior point. Gauss–Newton steps
now backtrack when the actual distance increases. Tests cover both ends,
both sides of the periodic seam, and points on or just off the surface.

An additional low-weight mesh limit remains: the same normalized drum
(radius 1, height 2, middle pole radius 1.25 and height 1, weight 0.0001)
can emit a 0.24448-radian normal change across a constrained chart seam
with a requested angle of 0.16. That seam is sampled before local triangle
refinement, which cannot split constrained segments. The seed-budget fix
does not resolve this separate seam-sampling limit; it is not counted as
a passing angular-control case.

Final validation: 765 all-feature workspace tests, formatting, both strict
Clippy configurations and 51 Python tests pass. The final executable
passes the same 192 builds and 96 exchanges, plus weighted barrel
exchanges at weights 100 and 10,000. Recent and targeted cached parity
scores and reverse-boundary results are unchanged.
History remains 1,085/1,243 analytic and 1,151/1,243 estimated calibrated;
all per-case pass flags are unchanged across all three populations.

## Seam and inverse-coordinate follow-up · December 15

The previously reported 0.24448-radian seam jump is resolved. Smooth
NURBS band and cap seams now check surface normals and chord distances
before becoming triangulation constraints. Subdivision happens once;
both copies of a periodic seam reuse the same point ids. Exact endpoint
coordinates are retained to avoid a duplicate cap endpoint caused by
floating-point interpolation. Creased charts retain their separate
one-sided handling. Seam refinement has explicit depth and point budgets.

Wider controls exposed four concave low-weight barrel/slice failures.
Their cap points were positionally close but their inverse surface
parameters still gave inaccurate normals. Both inverse search paths now
iterate to a rounding-scale stopping distance, while the public geometric
acceptance tolerance remains unchanged. A regression compares cap normals
against the meridian tangent independently; the old stopping criteria
fail it. Smooth triangle refinement can take 32 passes, still under the
four-million-point guard and with unchanged chord/angle criteria.

The expanded mesh regression covers 36 combinations: weights 0.0001,
0.001, 0.01, 1, 100 and 10,000; middle heights 0.4, 1 and 1.6; and middle
radii 0.65 and 1.25, with end radii 1 and height 2. All pass closure,
volume, sampled chord distance and the 0.16-radian normal-angle limit.
Each stays below 200,000 triangles. The sharper concave shoulders need
more triangles than the earlier convex-only controls.

The wider offline experiment uses seeds 20261216 and 20261217 across all
nine suites, indices 0–15, ordinary and stress: 576 build comparisons.
Indices 0–7 also undergo 288 assembly exchange checks. Four nearly
parallel block contacts disagree with OCCT; their
[raw controls](onshape-referee/offline-contact-controls.jsonl) retain
both readings and the independent polygon result. OpenKernel agrees
with that polygon calculation to 6.7e-16 relative volume, 4.5e-16
relative area and 1.4e-17 m centroid distance. The OCCT residuals reach
0.30 ppm, 0.54 ppm and 87.2 nm respectively. The four remain reported
comparison misses; no target values or thresholds were changed.

The weighted sweep covers barrel and slice, arguments
`[100,80,20,22,x,y,q]`, with x in {-8,8}, y in {-6,6} and q in
{0.0001,1,10000}. Raw before/after logs are retained locally under
`.referee/seam-followup/`. All these inputs are offline development data,
not native holdouts. No Onshape requests were made, and trial 01 is
unchanged.

Final release verification: all 24 weighted cases now pass, including the
four original TooFine failures; all 288 exchanges pass. The wider build
comparison is 572/576, with only the four recorded OCCT disagreements.
Formatting, both strict Clippy configurations, 766 all-feature workspace
tests and 51 Python tests pass. Every recent and history per-case score
flag is unchanged: recent calibrated remains 183/197 analytic and 191/197
estimated; history remains 1,085/1,243 and 1,151/1,243. Reverse-boundary
checks have no misses. These results do not establish fresh native parity.

## Composed feature fuzzing · December 15, 2026

A new [offline driver](onshape-referee/feature_fuzz.py) and
[Rust harness](crates/bench/examples/feature_fuzz.rs) exercise rounded closed
shells, rounded open trays, drilled shells and rimmed cups. Inputs vary
across three orders of magnitude, use thin through thick walls, and are
rotated and translated before measurement and exchange. The harness checks
B-rep validity, closed meshes and mesh volume; three families also have
independent analytic volume formulas. The cup's volume has no independent
formula in this harness. Exchange includes local XT/STEP round trips and
OCCT reimport of STEP assemblies. These are synthetic offline development
controls, not native holdouts.

The initial 256-case experiment exposed nine valid rimmed-cup failures.
The supporting circle of a fillet arc crossed the revolution axis, but
the actual trimmed arc stayed clear. Revolution now checks the radial
minimum over the used arc, including its interior extremum. It accepts
regular toroidal patches and continues to reject arcs that reach the
axis. Offset similarly permits an outer toroidal band certified by its
two coaxial circular boundaries, without permitting a complete torus to
close its central hole. This resolves a separate nearly full-height rim
fillet found by the broader part sweep. All ten
[original controls](onshape-referee/offline-feature-controls.jsonl) now
pass construction and OCCT assembly reimport.

The regression varies blend radii across the old half-cylinder-radius
limit at millimetre and metre scales, in rotated frames. It verifies
analytic volume and area before and after inward/outward offsets, mesh
closure, and the volume of a closed hollow shell. It fails against the
previous sources. Another regression rejects an arc that crosses the
axis between the old sampling points, for both full and partial turns.

Two initial drilled-shell inputs exceeded the available wall space;
one was rejected during offset validation, while the other reached a
triangulation error. They remain cached as unsupported collapse controls;
this change does not implement topology-changing offsets. The committed
generator keeps the offset bore clear of the inner side walls. On seed
20261219, 128 cases per family give 512/512 passing valid compositions,
including 128/128 OCCT assembly checks. Raw inputs, failures and results
are cached under `.referee/composed-fuzz/`.

The broader part sweep uses seed 20261218, all nine suites, indices 0–31,
ordinary and stress, with assembly checks at every fourth index. Two
nearly parallel unions still disagree with OCCT. The independent polygon
calculation agrees with OpenKernel within 4.5e-16 relative volume,
2.3e-16 relative area and 1.7e-17 m centroid distance; OCCT centroid
residuals are 23.2 and 12.9 nm. Both remain visible comparison misses in
[the contact controls](onshape-referee/offline-contact-controls.jsonl).
No comparison threshold was changed.

All per-case score flags remain unchanged in the 197-case recent replay
and 1,243-case history replay. Recent calibrated scores remain 183/197
analytic and 191/197 estimated; history remains 1,085/1,243 and 1,151/1,243.
Exact mode stays the default, compatibility mode remains opt-in, and
trial 01 is untouched. No Onshape calls were made.

Final verification: the broader replay is 574/576 with only the two
recorded OCCT disagreements; all 144 assembly checks pass. Formatting,
both strict Clippy configurations, 768 all-feature workspace tests and
51 Python tests pass. The final disk check leaves 142 GiB free.

## Sweeps, lofts, patterns and curved cuts · December 15, 2026

The [new driver](onshape-referee/shape_fuzz.py) and
[Rust harness](crates/bench/examples/shape_fuzz.rs) cover tapered elliptic
lofts, rational spline sections, twisted lofts, circular and spline-path
sweeps, overlapping/disconnected sphere patterns, eccentric sphere bores
and oblique torus cuts. There is no dedicated draft API yet; tapered lofts
are the draft-like controls here. Independent volume formulas cover the
lofts, sweeps and sphere patterns; Boolean partition conservation covers
the cuts. Twisted-loft area is additionally checked by NumPy tensor
quadrature of an independent trigonometric parameterisation.

Two general defects were found and fixed:

* A sphere with curved trims close to its pole could tessellate into
  multiple triangle fans sharing the same physical edge. A closed surface
  chart now represents each pole once, with its first regular boundary
  row kept clear of all hole loops. The regression spans 27 bore/scale/
  rotation combinations and checks closure, volume, sampled chord distance
  and normal angle. It fails against the previous implementation.
* Spline area integration treated a linear ruling as needing only one
  quadrature panel. Surface-area density is nonlinear even on a ruled
  loft. Refinement now compares one panel with two, driven by positive
  area density; all mass terms are accumulated on the refined panels.
  Existing knot/weight grading remains, and analytic surfaces retain their
  fixed rule. Refinement is bounded at 12 levels. Testing near-zero signed
  moments as a relative error initially caused excessive refinement; using
  area density avoids that cancellation problem. The new loft regression
  fails against the old integrator and passes at two scales.

Seed 20261220 first produced 192 geometry cases and found the polar mesh
failure. The wider seed 20261221 uses all eight families, indices 0–63:
512/512 final geometry checks pass. Independent area checks found 28/64
original twisted lofts over the existing 1e-7 tolerance, with maximum
relative error 0.0004119. After the fix, all 64 agree within 1.7e-14.
The independent 128- and 256-node rules agree within 3.4e-14. Separate
native OCCT constructions agree on volume, area and centroid for all 64
eccentric sphere bores. These controls are offline development data.

Exchange remains a separate result: 23/32 final assembly checks pass.
Eight encounter the existing STEP restriction on intersection curves
without an exact space curve. One twisted loft retains an OCCT area
comparison miss: OpenKernel and the independent integral agree at
0.366164665249672 m², while OCCT reports 0.366164706052711 m², about
0.111 ppm higher. No threshold was changed. The initial run also exposed
three disconnected-pattern cases that the exchange harness cannot compare
as one imported solid per part; multi-solid assembly handling remains a
coverage/capability gap. These results are not counted as exchange passes.

[Raw diagnostic controls](onshape-referee/offline-shape-controls.jsonl)
retain the original mesh input, all 64 before/after area comparisons, and
the exchange failures. Complete experiment logs are cached locally under
`.referee/shape-fuzz/`. Reproduce the wider run with the OCP environment:

```sh
.referee/venv/bin/python -B onshape-referee/shape_fuzz.py \
  target/release/examples/shape_fuzz --seed 20261221 --count 64 \
  --exchange-stride 16 --output .referee/shape-replay.jsonl
```

All per-case recent/history score flags remain unchanged after both fixes:
recent calibrated 183/197 analytic and 191/197 estimated; history
1,085/1,243 and 1,151/1,243. Exact mode remains the default. No Onshape
calls were made, and trial 01 remains unchanged.

Final verification: formatting, both strict Clippy configurations, 770
all-feature workspace tests and 51 Python tests pass. The sweep tests
finish in 0.24 seconds with the corrected area-driven refinement. Both
new regressions fail old sources. The final disk check leaves 140 GiB free.

## Tolerance-controlled STEP intersections and draft

STEP now exports regular intersection curves without an exact space-curve
reduction as cubic B-splines. The exporter solves points on the actual
intersection, splits at chart joins, and respects the parameter speed on
each side of a join or periodic seam. Fifteen interior probes per segment
must pass a quarter-tolerance check against the curve and both supports.
This adaptive numerical criterion has bounded refinement and reports
failure when unattainable; it is not a certified global error bound.
The original kernel body and existing analytic reductions stay exact.

The default fit tolerance is the smaller of 1% of body resolution and
1e-10 of the chart extent. `WriteOptions::intersection_tolerance` provides
an explicit tolerance in metres through the text, multipart and graph
writers. Surface parameter companions are emitted where available and
regenerated on re-export of imported space splines. This avoids inaccurate
projection by the receiver. Explicit trims can cross the periodic seam.
An exact rational reduction is traced in its own parameter domain, which
can differ from that of the intersection chart.

A related mass robustness fix chooses an integration origin on the actual
body boundary. An arbitrary plane origin far outside its trimmed face
previously amplified tiny spline-to-surface residuals in the moments.
The regression moves a plane's parameter origin by 100 metres while
holding the represented geometry fixed.

`draft_faces` adds signed neutral-plane draft to selected planar walls
and cylindrical/conical walls parallel to the pull direction. It fixes
the neutral section, rebuilds shared edges and vertices, and retains
unselected supporting surfaces. Positive angles remove material along
pull and widen bores. It supports partial selections, negative angles,
already tapered walls, and rigidly transformed pull frames. It rejects
caps, unsupported walls, invalid inputs and detected collapses. This is
a topology-preserving operation; arbitrary freeform walls and draft that
requires topology changes remain unsupported.

Offline validation (seed 20261222): **704/704 geometry cases** across eleven
families, including 192 draft cases checked against independent tapered
prism/frustum formulas. All cases check topology, rigid-motion mass
invariance and closed mesh volume. **43/44 second-generation exchange
cases** pass internal XT/STEP checks and OCCT. The remaining twisted-loft
case, index 48, differs only in OCCT area by 1.84e-7 relative. Independent
128- and 256-point tensor integration agree to 4.44e-16 relative and with
OpenKernel to 2.22e-16. No threshold was relaxed for it.

All **8/8 previously blocked curved-cut and torus-slice exchange cases**
from seed 20261221 now pass, including multipart files, placed assembly
instances and second-generation OCCT import. The combined exchange replay
is 51/52, with only the independent OCCT integration discrepancy above.
Inputs, outcomes and control calculations are cached in
`.referee/export-draft/`.

Final checks: fmt, strict default and all-feature clippy, **780 workspace
tests**, and **51 Python tests** pass. Every score flag is unchanged in
both the 197-case recent and 1,243-case history parity replays: calibrated
analytic/estimate totals remain 183/191 and 1,085/1,151 respectively.
Exact mode remains the default and parasolid-compat remains opt-in.
No Onshape requests were made and the frozen trial files were untouched.

## Draft blends, patterns and tangent/coincident controls

Added `contact_fuzz` and `contact_native.py`. The twelve families cover
planar and round draft followed by top-rim fillets, oblique split/rejoin,
drafted and rounded pegs on a base, touching/overlapping/disconnected
linear patterns, duplicate full-turn occurrences, overlapping circular
patterns, nearly tangent cylinders and spheres, and coincident blocks,
cylinders and cones with different parameter frames. Checks include
independent overlap formulas, Boolean conservation and commutativity,
rigid-motion mass invariance, topology, and closed mesh volume.

The initial thin-lens volume checks used a mesh chord tolerance based on
the uncut primitive size. That is too coarse to require 1% relative volume
accuracy for a lens much thinner than that tolerance. The harness now
also limits chord tolerance by `0.002 * volume / area`. This is a test
sampling correction; no production meshing threshold was relaxed.

Exact external cylinder line contacts still reject a union with four
sheets meeting along the contact curve. These are explicit expected
nonmanifold controls, not successful unions: intersection must be empty
and subtraction must preserve the source solid. The production Boolean
policy is unchanged. Point-contact spheres and regular separated or
slightly overlapping inputs retain their ordinary checks.

Fuzzing exposed the existing disconnected-pattern STEP assembly limit.
The writer now keeps every solid root of one body in the same child
product representation; the graph reader builds their material regions
and enclosed voids into that one part definition. Repeated and nested
placements keep sharing the definition. Flat `read_text` still returns
independent solids. The exchange harness now checks their aggregate
source mass and topology, meshes each imported solid, and compares
individual placed solids with OCCT. No numerical acceptance limit changed.
A regression covers all three schemas, enclosed cavities, repeated nested
placements and two export generations, and fails against the old writer.

Results:

- Seed 20261224: 768/768 defined controls, including 20 expected line-contact
  rejections. All 128 drafted/filleted models agree with independently
  built OCCT cones or ruled planar lofts followed by filleting, on volume,
  area and centroid.
- Fresh seed 20261225: 768/768 defined controls, including 25 expected
  line-contact rejections, and 48/48 second-generation assembly exchanges.
- All seven earlier disconnected-pattern exchange failures now pass.
- Fmt, strict default and all-feature clippy, 781 workspace tests and
  51 Python tests pass. No production Boolean or compatibility policy
  changed. No Onshape calls or frozen-trial modifications.

Evidence is cached under `.referee/contact-fuzz/`. Reproduction:

```sh
.referee/venv/bin/python -B onshape-referee/contact_fuzz.py \
  target/release/examples/contact_fuzz --seed 20261225 --count 64 \
  --exchange-stride 16 --output .referee/contact-replay.jsonl
.referee/venv/bin/python -B onshape-referee/contact_native.py \
  target/release/examples/contact_fuzz .referee/contact-replay.jsonl \
  .referee/contact-native-replay.jsonl
```

## Exact tangent unions as touching solids

Union now retains separately bounded material regions at exact line and
circular contacts. The contact classifier clips the analytic contact curve
to both face interiors; it records contact provenance without adding a
four-sheet edge. Assembly preserves independent closed boundaries and
checks that the retained faces belong to different material regions,
including after merging coincident faces. This changes the earlier
expected cylinder-contact rejections into actual successful unions.
No case IDs, generator names or compatibility thresholds enter the fix.

The result is a `BodyKind::Solid` with multiple material regions. Volume
and area are additive; the contact does not create a bridge. Regressions
cover unequal and reversed cylinders, rods on plates, conical generators,
torus/plane/cylinder/sphere contacts, transformations and reflection,
point containment, repeated unions, patterns, clipping, intersection and
subtraction. XT keeps the body; all three STEP schemas preserve the
independent solid roots and their grouping in an assembly part over two
exchange generations. The main regression fails on the previous code
with the original four-sheet contact rejection.

This is touching-solid support, not arbitrary non-manifold topology.
A contact that pinches one connected material region still returns
`Unsupported`, as do pinched cuts. A connected bridge regression checks
that no invalid manifold result is silently accepted.

Six new contact families extend the offline harness to eighteen families:
linear and circular cylinder chains, stacked torus chains, rods resting
on plates, torus plugs, and rods tangent inside a cylindrical cavity.
Existing draft/fillet, pattern and tangent/coincident Boolean controls
remain included, with independently varied dimensions and rigid poses.

- Seed 20261226: 576/576 geometry cases and 72/72 exchange checks.
- Fresh seed 20261227: 1,152/1,152 geometry cases and 72/72 exchange checks.
- All 45 exact cylinder contacts previously recorded as expected
  rejections now pass both geometry and exchange checks.
- Every score flag is unchanged in the cached 197-case recent and
  1,243-case history parity replays. Calibrated analytic/estimate totals
  remain 183/191 and 1,085/1,151 respectively.

Evidence is cached under `.referee/tangent-union/`. Reproduction:

```sh
.referee/venv/bin/python -B onshape-referee/contact_fuzz.py \
  target/release/examples/contact_fuzz --seed 20261227 --count 64 \
  --exchange-stride 16 --output .referee/tangent-replay.jsonl
```

Exact mode remains the default; parasolid-compat remains opt-in.
No Onshape requests were made and frozen trial files were untouched.

Validation: fmt, strict default and all-feature clippy, **786 workspace
tests**, and **51 Python tests** pass. No numerical acceptance limits were
relaxed. Cargo used the shared lock and at most eight jobs; free disk
space remained above 150 GiB.

## Single-region pinches and general volume boundaries

Exact Booleans now retain pinches within one connected material region as
`BodyKind::General`. Shared contact edges carry cyclic radial face uses;
shared vertices can connect multiple surface fans. Front/void and
back/material sectors are assembled independently, so a cavity touching
the exterior stays a separate void region. Independent touching solids
continue to use the earlier multi-region Solid representation.

Regressions cover a bridged pair of tangent cylinders, internally tangent
bores, circular torus cavities, slab pinches and crossed-cylinder vertex
pinches. They exercise transformations before the Boolean, subsequent
Booleans and plane splits, containment, analytic mass, balanced meshes,
and two-generation XT round trips. Corrupt radial order is rejected by
the checker and XT writer. General-body STEP export, mixed-dimensional
Booleans, and offsets/blends on general bodies remain unsupported.

Offline fuzzing found four supporting defects:

- Tangent contact clipping used ill-conditioned double roots after a
  rotation. Contact curves now clip against adjacent boundary supports.
  Their endpoints also split newly created incident curves, including
  closed bore rims. Planar mesh charts use each shared vertex's mesh point.
- A doubly periodic face cut only along seams was integrated and meshed as
  a zero-width band. Balanced opposite uses now preserve the whole surface.
- Trimmed spline-face mass depended on pose by a few parts per million.
  The outer Green boundary integral now adapts across surface knot spans,
  with a geometric absolute floor for cancelling contributions. The new
  reflection regression fails with the previous integrator (volumes
  55.17219853685849 versus 55.17230487449841) and passes with the fix.
- An 18 µm spline fillet met positional accuracy but missed the existing
  wall tangency check. A patch that fails the wall check now retries with
  positional error bounded by body resolution and minimum rolling-ball
  radius. Already sound fits are retained: globally tightening the fit
  exhausted the bounded station cache on other valid cases. Both paths
  have regressions. Tangency, fold and resource checks stay unchanged.

The new ten-family harness covers four pinch families, spherical/toroidal/
conical shells, variable fillets on spatial spline rails, and circular or
elliptical sections swept along 3D spline paths. Geometry checks include
analytic controls where available, topology, XT, mesh boundary balance,
reflection invariance and sampled fillet tangency. Ordinary bodies also
have sampled second-generation STEP assembly exchanges through local OCCT.

The initial exploratory cache includes a wrong bridge-volume formula,
mesh resource-limit errors from unnecessarily tiny shell chord settings,
and correctly rejected folded spline offsets. These are retained as
exploration, not reported as kernel passes. The final harness corrects
the bridge formula, checks mesh error against chord distance, and bounds
valid spline-fillet radii using sampled rail curvature. Production offset
fold checks and numerical acceptance thresholds were not relaxed.

- Replayed pinch seed 20261228: **128/128** geometry controls pass.
- Fresh seed 20261229: **320/320** geometry controls and **12/12** OCCT
  exchanges pass. Every geometry control includes an XT round trip.
- Wider seed 20261230 initially passed 639/640 geometry controls and
  12/12 sampled OCCT exchanges. Its one small-fillet failure is fixed.
  Final replay passes all **104/104** spline-fillet controls from the two
  fresh seeds and the earlier exploratory seed, including XT and tangency.
  The remaining 576 wider-run controls were unaffected by the fillet fix.
  Eight additional spline assembly exchanges pass geometry checks: six
  within the normal 20-second Rust subprocess limit, two in a separately
  recorded 120-second diagnostic run. Those two took 45.8 and 41.6 seconds
  in Rust (52.5 and 43.3 seconds including OCCT). Their roughly 1 MiB STEP
  assemblies pass OCCT validity and mass checks. The original timeouts
  remain cached; no geometry thresholds or default timeout were changed.
- Earlier-operation seed 20261231: **288/288** controls and **36/36**
  exchanges pass across draft/fillet combinations, patterns and contacts.
- All score flags in the cached 197-case recent and 1,243-case history
  parity replays are unchanged: analytic/estimate calibrated totals remain
  183/191 and 1,085/1,151. No new native measurements were taken.
- Fmt, strict default and all-feature clippy, **794 workspace tests** and
  **51 Python tests** pass. Builds used the shared Cargo lock and at most
  eight jobs; available disk space remained above 150 GiB.

Evidence, exploratory failures and pinned offline executables are cached
under `.referee/general-volume/`. This is synthetic offline coverage, not
new Parasolid validation. Reproduction:

```sh
.referee/venv/bin/python -B onshape-referee/general_fuzz.py \
  target/release/examples/general_fuzz --seed 20261229 --count 32 \
  --exchange-stride 16 --output .referee/general-replay.jsonl
```

Exact mode remains the default and parasolid-compat remains opt-in. No
Onshape calls, credential reads, or frozen-trial modifications were made.

## Exchange profiling and General boundary STEP · 2026-12-15

The two slow spline-fillet assembly exchanges (seed 20261230, indices 25
and 16) were profiled with macOS `sample`, using the pinned previous
executable and identical synthetic inputs. About half the sampled stacks
were in sample-cloud nearest lookup; about three quarters included mass
integration. STEP serialization was not the dominant cost.

The exact nearest lookup now uses a balanced spatial hierarchy, retaining
first-index ties. NURBS integration contracts the held parameter once per
strip, reuses child quadrature panels, and recognizes complete spline
patch boundaries by their knots, poles and normalized weights. Regression
checks compare nearest queries to brute force and prepared rational/high-
degree/periodic derivatives to direct evaluation. Integration tolerances,
mesh accuracy and exchange validation are unchanged.

| Seed 20261230 index | Previous Rust exchange | Final Rust exchange, two runs |
| --- | --- | --- |
| 25 | 45.8 s | 16.14 / 15.69 s |
| 16 | 41.6 s | 13.61 / 13.64 s |

Both fit the original 20-second Rust subprocess limit. Profiles and staged
benchmarks are in `.referee/exchange-profile/`, including the baseline and
final STEP payloads. These timings include all existing Rust round-trip,
assembly, mass and geometry checks, not just writing a string.

General bodies now have an explicit AP214/AP242 boundary-only STEP path:
`write_general_boundary` / `read_general_boundary`. It preserves oriented
faces and shared edge/vertex contacts, using non-manifold surface shape
representations. It does **not** preserve material/void regions or cyclic
radial fin order: imported General surface bodies have zero material
volume. XT remains the volume-preserving exchange. The ordinary STEP writer
still rejects General bodies. Local vertex tolerances are declared through
common STEP uncertainty (at least twice the largest local tolerance), so
individual tolerances are lost and import resolution can be coarser. This
supports the tolerant contact vertex found by the wider replay without
moving its geometry. Edge tolerances, assemblies, wire/acorn components,
inverted material faces and AP203 are outside the new boundary profile.

A complete torus with opposite uses of a contact seam needs an export-only
partition at the opposite parameter circle; otherwise OCCT interprets the
two coincident loops as a zero-width band. Both periodic directions and
curve senses have regressions. Round trips check shared contact topology,
area, face orientation via signed mesh volume, and mesh boundary balance.
The local OCCT checker separately verifies every imported face, absence
of solids, surface area and surface centroid.

Continued fuzzing found two more general exchange defects and one blend
resource defect:

- Partial ellipses export as exact bounded rational quadratics, with
  parameter curves evaluated in the rational master's parameter domain.
  This avoids OCCT reprojecting periodic ellipse arcs at shared junctions.
  Identical supports used by split faces share one STEP surface entity.
  No geometric approximation is introduced in the 3D ellipse master.
  The original centroid and area thresholds are retained.
- XT full-turn validation now allows arithmetic roundoff when subtracting
  shifted parameters. One full circle had a span one ulp above 2π. The
  allowance scales with machine epsilon, not geometric tolerance; endpoint
  checks remain and a genuine extra turn is rejected by the regression.
- A valid spline fillet exhausted its 65,536-entry station memoization
  cache. A full cache now clears and continues instead of reporting invalid
  geometry. The independent control-grid limit, fold rejection, tangency
  and positional checks remain in force.

The initial 320-case run (20270101) recorded one spline cache failure.
Its first General STEP checks also exposed the torus partition issue and
an OCCT checker unit-conversion error; those initial outcomes remain in
the cache. A subsequent 640-case run (20270102) passed 639 geometry cases
and 38/39 sampled exchanges, identifying the XT full-turn and partial
ellipse issues above. Corrected replay evidence is recorded separately,
not substituted for these original observations.

Final corrected replay passes **384/384** General geometry and boundary
exchanges across both seeds, plus the original spline cache failure.
The fresh 288-case earlier-operation control (seed 20270103) passes
**288/288** geometry checks and **36/36** sampled ordinary OCCT exchanges
on the updated exporter. These cover draft/fillet combinations, patterns,
coincident faces, touching solids and shells. Each General boundary replay
uses two STEP generations and checks the second in OCCT. Intermediate
replays and their remaining centroid failures are retained separately.

Both optimized slow exchanges also pass OCCT under the original Rust
subprocess timeout: 22.37 / 15.39 seconds including OCCT. The measured
`candidate-03` STEP payloads are byte-for-byte identical to the previous
slow exports. The recent 197-case and history 1,243-case cached parity
flags remain unchanged (calibrated analytic/estimate totals 183/191 and
1,085/1,151). All 51 Python tests pass. These are offline controls, not
fresh native parity evidence.

Reproduction for the wider General campaign:

```sh
.referee/venv/bin/python -B onshape-referee/general_fuzz.py \
  target/release/examples/general_fuzz --seed 20270102 --count 64 \
  --exchange-stride 16 --output .referee/general-exchange-replay.jsonl
```

No Onshape calls, credential reads or frozen-trial changes were made.
Exact mode stays default and parasolid-compat stays opt-in. Builds used
one shared Cargo lock, at most eight jobs and over 150 GiB free space.

Final gates pass: fmt, strict default/all-feature clippy, **801 Rust
workspace tests** and **51 Python tests**. Source and executable hashes,
profiles, timings and all intermediate/final fuzz outcomes are retained
under `.referee/exchange-profile/`.


## Curved shell and spatial operation expansion · December 15

The offline `general_fuzz` harness now has 17 families. New controls cover
closed/open periodic spline shells, tapered spline shells, rational spline
rails with variable fillets, reversed radius laws and round/elliptical sections
on multi-turn 3D helical paths. Constant-section shell volume has an independent
Steiner area/perimeter check with an explicit fitted-surface resolution bound.
The existing mass, reflection, topology, mesh, XT and STEP thresholds remain.
`--kinds` selects families and each cached row records construction, mass, mesh
and exchange timings.

Close but disjoint spline offset walls could exhaust the generic intersection
tracer's 100,000-cell search. A conservative preliminary test now extracts
positive-weight rational Bézier patches through knot insertion, tests control
hull projection intervals and subdivides uncertain patches. It reports an
empty intersection only when every patch pair has a separation proof beyond
tolerance and floating-point allowance. Bounded proof resources fall through
to the original tracer; neither search tolerances nor geometry are relaxed.
Regressions include rational/unclamped extraction, crossing/near-touching
patches, rigid transforms and closed/open straight/tapered shell construction.

A second defect was fixed in mass integration: planar caps bounded by implicit
intersection curves need adaptive boundary quadrature too. Previously only
spline supporting surfaces received that treatment. A small tapered shell's
volume drifted by about 0.42 ppm through STEP; the regression checks two
generations at the existing 1e-8 relative volume/area thresholds.

Raw pilots, intermediate failures, local CPU profiles and final replay evidence
are retained under `.referee/curved-ops/`. The initial 28-case pilot had 12
harness failures from an overly exact loft-cap normal comparison; the corrected
12-case shell pilot found three real intersection-search failures and one STEP
mass failure. The independent pre-fix 160-case campaign (seed 20270105) passed
160 geometry and 20 sampled OCCT exchanges across analytic shells, spline
fillets and 3D paths. These are development tests, not native parity holdouts.

The first wider run (seed 20270106, 24 per family) found a further 13.5 ppb
reflection-volume drift on a thin tapered shell. The adaptive quadrature's
absolute budget was being granted to every trim segment independently. The
budget is now shared across the face's segments, with the same quadrature
threshold and depth limit; the geometry, reflection and exchange regression
checks are unchanged. Both failing mass fixtures now have regressions. The absolute geometric scale
is also computed once per face, instead of once for every trim segment.

OCCT measurement remains a separate limitation on tapered spline shells.
Its ordinary volume/area integrator gives different values as epsilon changes
from 1e-6 through 1e-14. Supplying additional NURBS parameter curves did not
resolve it and that export experiment was discarded. Diagnostic C2 continuity
splitting before integration matches the original kernel mass/centroid at the
unchanged exchange thresholds on all 20 assembly occurrences from three
fixtures (seed/index 20270104/0, 20270106/0 and 20270106/12). The original OCCT
solids are valid; some split diagnostics have invalid topology, so those
diagnostics are **not** substituted for passing exchange results. Span-aware
Gauss–Kronrod volume integration also agrees closely on the first fixture,
but its tighter 1e-9 attempt exceeded a 60-second diagnostic limit. The raw
ordinary-OCCT mismatches stay recorded and require further referee work.

Reproduce the expanded campaign and independent spline-shell controls with:

```sh
.referee/venv/bin/python -B onshape-referee/general_fuzz.py \
  target/release/examples/general_fuzz --seed 20270106 --count 24 \
  --exchange-stride 12 --output .referee/curved-replay.jsonl
.referee/venv/bin/python -B onshape-referee/general_fuzz.py \
  target/release/examples/general_fuzz --seed 20270107 --count 32 \
  --kinds shell_spline shell_spline_open shell_spline_taper \
  --exchange-stride 0 --output .referee/curved-shell-controls.jsonl
```

No Onshape calls, credential reads or frozen-trial edits were made. Trial 01's
original pinned executable is still on the offline Vizcom Mac. The December 16
12:57pm Pacific hold and documented replacement-trial procedure in TRIALS.md
remain in force. Exact mode remains default; parasolid-compat is opt-in.

Final pinned-build results: **408/408** geometry checks on the corrected
20270106 replay, **32/34** ordinary/boundary OCCT exchanges, and **96/96**
additional spline-shell geometry checks on fresh offline seed 20270107. The two
remaining exchange comparisons are the tapered-shell OCCT mass discrepancies
described above; no acceptance threshold was changed. The 408-case exploratory
file is retained separately; release rebuilds overlapped its final families,
so final results come from the immutable `candidate-01` replay, not that file.

The spline-shell CPU sample was dominated by hidden-contour searches and NURBS
inversion. A paired two-run benchmark on the previously successful straight
spline shell (20270104/2) improves whole-example time from 2.50 s to 0.0906 s
(about 28×); shell construction itself drops from roughly 2.45 s to 0.05 s.
The original failing straight/tapered construction fixtures also complete now.

Fmt, strict default/all-feature clippy, **805 Rust workspace tests** and
**51 Python tests** pass. Every cached recent/history parity pass flag remains
unchanged versus the preceding release, including calibrated analytic/compat
totals 183/191 and 1,085/1,151. All work used at most eight Cargo jobs under the
shared build lock and retained more than 160 GiB free. The pinned executable,
source hashes, timing rows and diagnostic scripts are in `.referee/curved-ops/`.

The two previously slow spline-fillet exchanges still pass under the original
20-second Rust limit: 15.96 / 13.99 s in Rust and
22.73 / 15.76 s including OCCT. Their STEP payloads
remain byte-for-byte identical to the earlier exports.

## Cubic variable fillets, closed spatial sweeps and fitting performance

The general-operation harness now has **25 families**. New coverage includes
cubic and strongly weighted rational spline rails, stronger radius variation,
partial and reversed spatial paths, and closed nonplanar paths with circular,
elliptical and lobed spline sections. Sweep volume is checked independently
against section area times sampled path length. Geometry, mesh closure,
reflection, XT and two STEP generations retain their existing checks.

Three general numerical defects were exposed by these controls:

- Surface fitting refined every knot span in a selected direction, even when
  error was confined near a curvature change. The fitter now subdivides the
  failing spans and still checks all three existing probe grids at unchanged
  thresholds. It retains the 400,000-control-point bound and has a 64-round
  refinement limit. A separate piecewise-cubic regression verifies dense
  samples and a compact control net; the original fitter exhausts its resource
  bound on that same test. Seven of eight new cubic-fillet pilot cases timed
  out before this fix; all eight pass the corrected pilot.
- The endpoint extension of a rational rail used a fixed sampling interval.
  The two extrapolation estimates can disagree even for a tiny extension.
  Sampling now refines for at most eight rounds while preserving the position
  test and the limit on extrapolation distance. The failing fixture and its
  reversed radius law have regressions.
- Rolling-ball Newton iteration stopped at a positional residual that could
  differ slightly between neighboring stations. Those small jumps could
  become contact-normal errors in the fitted patch. Station convergence is now
  tighter, with a coordinate-roundoff floor. The failing small rational fillet
  and its reversed radius law pass dense contact checks. Further reducing the
  fitting tolerance or subdividing contact spans did not fix the cause; those
  experiments were discarded. No geometric acceptance threshold was relaxed.

The profile also motivated degree-specialized basis recurrence and shared
basis evaluation on fitting verification grids. The recurrence preserves its
arithmetic and is checked against de Boor evaluation at nonuniform/repeated
knots and endpoints. Exact mode remains default and compatibility reporting
remains opt-in.

The exploratory 360-case run (20270110) found the endpoint failure; the next
240-case run (20270111) found the station-convergence failure. Each passed
28/30 ordinary OCCT exchanges before the final fix. Strong rational cubic
fillets have roughly 3 ppm volume and 30–37 ppm area differences against
ordinary OCCT integration. C2/C3 continuity-split diagnostics do not establish
agreement and can make invalid topology, so these are unresolved exchange
failures, not corrected scores. The discrepancy could be in integration or
exported geometry and needs further investigation.

The wider 80-case general/shell control run (20270112) passes 79/80 geometry
checks. Its `general_bore` index 7 returns `Unclassified` on both the baseline
and candidate; the cached reproducer remains an open Boolean-classification
gap. It is not included in the fillet/sweep pass counts.

All local evidence, failures, rejected experiments, profiles and executable
pins are cached in `.referee/spatial-ops/`. These are development controls,
not native holdouts or evidence of improved Parasolid parity. No Onshape
calls, key reads, frozen scoring changes or trial edits were made. The
December 16 12:57pm Pacific hold and TRIALS.md's original/replacement frozen
trial procedure remain in force.

Final pinned-build results: **360/360** geometry on seed 20270110,
**240/240** on seed 20270111, and **8/8** original cubic reproducers on seed
20270108. The 30 sampled STEP assemblies were rerun on this build using
separate OCCT processes with a 60-second measurement limit: **28/30** pass;
both failures are the rational-cubic mass comparisons described above, and
none timed out. The final source, binary hashes and diagnostic scripts are
retained with the raw rows. Rebuilding after the API comment update produced
the identical executable.

```sh
.referee/venv/bin/python -B onshape-referee/general_fuzz.py \
  target/release/examples/general_fuzz --seed 20270111 --count 16 \
  --exchange-stride 8 --output .referee/spatial-replay.jsonl \
  --kinds spline_fillet spline_fillet_rational spline_fillet_reverse \
  spline_fillet_cubic spline_fillet_cubic_rational spline_fillet_tapered \
  spatial_sweep spatial_ellipse spatial_helix spatial_helix_ellipse \
  spatial_partial spatial_reverse spatial_closed spatial_closed_ellipse \
  spatial_closed_lobed
```

Fmt, strict default/all-feature clippy, **810 Rust workspace tests** and
**51 Python tests** pass. Every strict/calibrated flag on the 197 recent and
1,243 historical cached parity rows is unchanged; calibrated analytic/compat
totals remain 183/191 and 1,085/1,151. Builds used the shared lock, at most eight
Cargo jobs and more than 160 GiB free.

Quiet paired two-run timings compare the pinned baseline with the final
candidate. Exchange time below covers the Rust example, including its internal
STEP generations and checks; external OCCT measurement is separate.

| Synthetic fixture | Baseline | Candidate | Speedup |
|---|---:|---:|---:|
| Spline fillet (20270106/7) | 6.95 s | 1.78 s | 3.9× |
| STEP assembly (20261230/25) | 16.04 s | 4.58 s | 3.5× |
| STEP assembly (20261230/16) | 14.03 s | 4.72 s | 3.0× |

Both slow exchange fixtures also pass OCCT's ordinary validity and unchanged
mass/centroid comparisons on the final build. Isolated import/measurement
worker times improve from 7.89 to 2.79 s (index 25) and 2.26 to 1.44 s (index
16). An intermediate pre-convergence-fix export stalled in OCCT integration;
that raw diagnostic remains cached, but the final exports pass under a
30-second worker limit. These two additional exchanges are separate from the
28/30 new-family sample above.

## Tangent-bore classification and rational mass integration · 2026-12-15

The transformed tangent bore from seed 20270112/index 7 is fixed. The same
cylindrical loop uses its contact generator twice. Projection roundoff placed
the two periodic copies about 1.3e-10 radians apart; choosing a reference beside
that seam left the face without a usable interior sample. Reference selection
now prefers actual boundary edges over doubled seams, including within each
bounded sampling group. Seam-only loops retain their fallback. The regression
checks the original pose, two nearby rotations, topology, mass and meshing.

Wider General-body fuzzing found a second baseline failure at 20270113/85.
The generic circle/cylinder solver split an exact tangent into two roots about
24 nm apart. The resulting tiny arc could not support reliable radial order.
For a circle perpendicular to the cylinder axis, the new analytic path uses
the radical axis of their circular sections and the existing conic/plane
solver. It factors the radius difference before squaring and retains the
machine-roundoff tangency bound. Tests distinguish a tangent from nearby
secants and disjoint circles at several scales after a rigid transform. No
linear tolerance or acceptance limit was relaxed. The STEP local-uncertainty
regression now assigns its vertex tolerance explicitly: improved intersection
accuracy removed the numerical error that its old fixture relied on. The XT
full-circle regression likewise constructs its shifted trim explicitly and
still rejects a real extra turn.

The strongly weighted rational-cubic mass differences were **referee integration
errors**, not incorrect OpenKernel geometry or STEP surfaces. They already
occur on the unfilleted blank. Independent one-dimensional section integrals
and direct two-dimensional Gauss integration of OCCT's imported surfaces,
split at knots, agree with OpenKernel. For the 20270111/0 blank, volume is
0.0003389406277072392 m³ and area is 0.032188837152863144 m²; ordinary OCCT gives
0.0003389392191737829 m³ and 0.0321878487180187 m². Tightening its requested
accuracy does not remove that bias. The earlier failed comparisons remain
cached, and invalid continuity-split experiments remain rejected.

The local referee now integrates rational B-spline faces directly through
OCCT's public surface and trim APIs. An adaptive Green integral gives area;
the divergence theorem supplies volume, centroid and inertia. Integration
splits at surface knots, trim knots and trim/surface-knot crossings, uses a
common local origin, and has a 20-level depth limit and a two-million-surface-
evaluation limit per face. Embedded Gauss 7/Kronrod 15 shares the error-estimate
evaluations; chart-axis selection keeps repeated primitive integrals short.
Non-rational shapes
retain the ordinary fast path; mixed bodies combine ordinary signed face
moments with rational moments about the same origin. This calculation uses no
OpenKernel expected values and changes no comparison threshold. Failure to
converge is an error, never a successful comparison.

Seven OCP regressions cover the embedded rule's polynomial moments, a weighted
rectangle, a trimmed hole under rigid motion, a rational box with analytic
moments, a mixed planar/rational box with rotated inertia, rational sphere/torus
poles and seams, and dense knot spans in either chart direction. All pass:
`.referee/venv/bin/python -B onshape-referee/occt_mass_checks.py`.
All five previously failing rational-cubic STEP assemblies also pass the
unchanged validity/mass/centroid checks, covering 32 solid occurrences. Their
final import/measurement workers take 3.1–12.4 seconds under the 60-second limit
(down from 5.3–20.5 seconds before embedded quadrature).
These corrected referee results do not revise historical native scores or
establish any fresh Parasolid parity improvement.

Evidence, original failures, rejected diagnostics and immutable binaries are
under `.referee/bore-rational/`. No Onshape calls, key reads, frozen-trial changes
or scoring changes were made. Exact mode remains default and compatibility
mode remains opt-in. The hold and replacement-trial procedure in TRIALS.md
still apply.

The final Rust pin passes **1,024/1,024** General-body cases (seeds 20270113 and
20270115), including the new circular-root reproducer, with **32/32** sampled
General boundary exchanges. Fresh seed 20270114 passes **240/240** geometry
cases across six spline-fillet and nine spatial-path families, including
reflection, mesh and XT checks. The first exchange replay exposed the new
referee's work limit on two helical sweeps; embedded quadrature and choosing
the primitive's chart direction address that integration cost. The original
failed worker logs are preserved.

Fmt, strict default/all-feature clippy, **811 Rust workspace tests**, **51
Python tests** and the **7 OCP controls** pass. Every strict/calibrated and
count flag on the 197 recent and 1,243 historical cached native rows remains
unchanged; calibrated analytic/compat totals are still 183/191 and 1,085/1,151.

Paired two-run timings against the previous release show no material kernel
regression: the reference fillet is 1.756→1.760 s and the two slow Rust STEP
assemblies are 4.499→4.493 s and 4.646→4.655 s. A native profile of the slowest
fresh cubic fillet points to rolling-ball stations/surface fitting, followed
by mass integration. The raw profile and phase timings are cached for further
optimization; this round does not claim another kernel speedup. Shared-lock
builds used at most eight jobs, with more than 160 GiB free throughout.

The final optimized referee replay passes **20/20 STEP assemblies**: all five
saved rational-cubic failures (32 solid occurrences) and all 15 fresh sampled
assemblies (75 occurrences). Both previously work-limited helical sweeps now
pass. Fresh import/measurement workers take 0.13–2.81 seconds. The two original
bore reproducers also pass two additional General-boundary exchanges on the
final Rust pin. These remain offline development controls, not native holdouts.

## Broader controls and spline derivative performance · 2026-12-15

Native profiles identify two general sources of avoidable work: dynamic de
Boor work arrays in cubic variable fillets, and unused second derivatives in
mass quadrature over traced intersection curves. Degrees 0–7 and the first
three homogeneous evaluation orders now use fixed-size arrays and compile-time
loop bounds; higher degrees and orders retain the original evaluator. Curve
speed and tangent evaluation request only the first derivative. Mass quadrature
uses a point/first-derivative path, avoiding neighboring surface projections
that were needed only for the unused second derivative.

Exact differential regressions cover nonuniform/repeated knots, endpoints,
fallback degrees/orders, rational and polynomial curves, periodic wrapping,
clamping, trims, and open/closed intersection charts including chart boundaries.
Integration rules, fitting limits and geometric acceptance checks are unchanged.
Implementation commits: `7ea54ab`, `ef4faa5`, and `17ff264`.

Quiet paired timings on this Mac compare `a730c80` with the final candidate.
Each entry is the mean of two runs per executable, alternating their order.
All ten paired outputs are byte-identical, including both STEP assemblies.

| Synthetic fixture | Previous release | Candidate | Reduction |
|---|---:|---:|---:|
| Cubic variable fillet (20270114/14) | 5.237 s | 4.845 s | 7.5% |
| Rational cubic variable fillet (20270111/8) | 3.796 s | 3.479 s | 8.4% |
| Reference spline fillet (20270106/7) | 1.759 s | 1.624 s | 7.7% |
| Rust STEP assembly (20261230/25) | 4.478 s | 4.295 s | 4.1% |
| Tapered spline-shell STEP assembly (20270117/0) | 11.258 s | 6.371 s | 43.4% |

These are fixture measurements, not a kernel-wide speed guarantee. The
remaining cubic-fillet costs include rolling-ball stations, surface fitting
and mass integration. Raw profiles and paired outputs are retained. Broader
fuzz timing rows can overlap tests and are not used for these comparisons.

The final pin passes **1,072/1,072** geometry controls: a 320-case shell/General
replay plus 752 fresh cases spanning 47 families. Coverage includes composed
shells, drafts, patterns, tangent/coincident Booleans, curved/spline shells,
variable spline fillets and spatial sweeps. Fresh seed 20270120 adds **192/192**
ordinary/stress controls in the oblique, spherical and extended suites against
local OCCT and the available analytic formulas.

All **47 sampled exchanges** pass: four General-boundary checks and 43 solid
assemblies. The final solid exports are byte-identical to their checked cached
outputs. Replaying those 43 assemblies plus eight saved shell/rational-cubic
reproducers with the final referee passes **51/51 assemblies**, with all **491
solid occurrences** valid and matched. Earlier failures are preserved.

The tapered-shell check exposed ordinary OCCT mass-integration bias on a
polynomial ruled B-spline face. The referee's bounded span integrator now
covers these patches as well as rational B-spline faces (`ff766bb`). Linear
polynomial rulings have at most cubic volume-moment densities; an embedded
Gauss 3/Kronrod 7 rule avoids unnecessary inner evaluations while still testing
the nonpolynomial area density. Tolerances, recursion limits and the
two-million-evaluation cap are unchanged. Closed-form parabolic-prism moments
and ruled-saddle area extend the local OCP controls to **nine passing tests**.
General polynomial patches of higher degree in both directions retain the
ordinary OCCT path: attempting wider integration exceeded the work budget on a
saved fillet. That diagnostic is preserved and is not counted as a pass.

Fmt, strict default/all-feature clippy, **814 Rust workspace tests**, **51 Python
tests**, and the **9 OCP controls** pass. Every strict/calibrated and count flag
on the 197 recent and 1,243 historical cached native rows is unchanged. These
are offline development controls, not new native holdouts or a parity gain.
Exact remains default, compatibility mode opt-in. No Onshape calls, credential
reads, calibration changes or frozen-trial changes occurred. Builds used the
shared Cargo lock, at most eight jobs, with over 150 GiB free.

Inputs, executable/source hashes, scripts, profiles, raw failures and complete
results are cached in `.referee/wide-perf/`. Final evidence includes
`manifest-final.json`, `bench-final.json`, `fuzz-final.jsonl`,
`exchanges-final.jsonl`, `final2-exchanges.json`, `analytic-complete-*.jsonl`,
`gates-final.log`, `validation-final.log`, `parity-complete.log` and
`occt-checks-complete.log`. Exploratory pin/launch corrections are recorded in
`EXPERIMENTS.txt`; immutable baseline and final candidate pins are identified
by the final manifest.

## Overnight families and surface-query performance · 2026-12-15–16

Nine new synthetic families extend the offline controls: eccentric and
reversed multi-section ellipse lofts, homothetic lobed spline lofts, rational
spatial paths, circular/elliptical sweeps across inflections, reverse helices,
spline tubes open at both ends, and open tapered spline shells. The quadratic
loft section law gives a closed-form volume; sweep volumes use independently
sampled path lengths. Each geometry control also checks topology, mass, mesh
balance/volume, reflection invariance and XT round trips (`981c292`).

Profiles of the current tapered-shell export show duplicated nearest-point
searches inside intersection projection. A combined normal/distance query
shares that search and its final surface evaluation. Point-only NURBS surface
queries now skip basis slopes and unused partials, preserving the value
recurrence and summation order. Differential regressions cover rational and
polynomial nets, repeated knots, periodic/clamped parameters, degenerate
patches and high-degree fallbacks (`d028c83`). No geometric tolerances or
acceptance rules changed.

The final pin passes **588/588 geometry controls**: 12 cases in each of the
25 existing General/shell/blend/path families and 32 cases in each of the
nine new families. Another **192/192** ordinary/stress controls pass in
oblique, spherical and extended suites on fresh seed 20270123. All **18 new
STEP assemblies** pass local OCCT validity/mass checks (126 solid occurrences);
the final build's exports are byte-identical to those checked outputs.

Quiet paired benchmarks compare `a80a192` with `d028c83`, two runs per binary
per fixture, alternating their order. All ten paired outputs are
byte-identical, including both complete STEP assemblies.

| Synthetic fixture | Previous release | Final pin | Reduction |
|---|---:|---:|---:|
| Cubic variable fillet (20270114/14) | 5.074 s | 4.736 s | 6.7% |
| Rational cubic fillet (20270111/8) | 3.515 s | 3.360 s | 4.4% |
| Reference spline fillet (20270106/7) | 1.650 s | 1.589 s | 3.7% |
| Rust STEP assembly (20261230/25) | 4.374 s | 4.298 s | 1.7% |
| Tapered spline-shell STEP assembly (20270117/0) | 6.423 s | 3.940 s | 38.7% |

These are fixture measurements, not a kernel-wide speed guarantee. Fuzz
phase timings may overlap other validation work and are not quiet benchmarks.
Fmt, strict default/all-feature clippy, **816 Rust workspace tests** and **51
Python tests** pass. All 1,440 cached native strict/calibrated/count flags
remain unchanged. These offline controls do not establish a native parity
gain. No Onshape calls, credential reads or frozen-trial changes occurred.
Builds used the shared Cargo lock and at most eight jobs, with over 150 GiB
free. Source/executable hashes and complete evidence are in
`.referee/overnight-perf/`, including `manifest-final.json`, `bench-final.json`,
`fuzz-final.jsonl`, `exchanges-final.json`, `analytic-complete-*.jsonl`,
`gates-final.log`, `validation-final.log` and `finalize.log`.

The bounded overnight soak uses frozen local executables and Python sources
with SHA-256 verification, fresh seeds beginning at 20270400, and all 67
General/contact/composed-feature/shape families. It runs eight cases per
family per round and samples one exchange from every family. Geometry and
exchange failures are recorded separately, along with each input and phase
timings where available. Solid exchange workers retain raw STEP output and
OCCT measurements. The run is serial, uses reduced process priority and at
most eight Rayon threads, and uses an eight-hour budget, finishing the current
bounded case before stopping. It also stops at a 12 GiB free-space floor,
after 50 failures for review, or when a `STOP` file is placed in its cache
directory. It performs no builds or native calls. Deadline/explicit-stop
paths and the frozen-source exchange worker have been checked.

The corrected run started December 15 at 11:14pm Pacific, with its budget
ending around 7:14am December 16. Its first launch incorrectly resolved the
virtual-environment Python symlink, so its 17 exchange workers lacked OCP.
That run was stopped; it is retained under `soak-launch-01/` and is not counted
as successful exchange validation. The corrected launcher preserves the venv
path and checks OCP and NumPy before starting. Other rejected setup attempts
are recorded in `EXPERIMENTS.txt`.

The live status, complete result stream, pinned assets, source manifest and
plan are in `.referee/overnight-perf/soak/`. An incomplete or still-running
soak is not counted as a completed validation run. Onshape remains held until
December 16, 2026, 12:57pm Pacific; the registered trial and fallback rules in
TRIALS.md remain unchanged. Exact is default and compatibility mode opt-in.

## Overnight soak recovery and showcase foundations · 2026-12-16

The completed eight-hour soak recorded 58,689 geometry checks with eight
failures and 7,335 exchange checks with ten failures. Original pins and outputs
remain untouched. All 18 saved failures now pass their targeted replay/control.
The first setup-only launch with missing OCP remains excluded.

General corrections: sphere charts avoid noncircular trims near poles; spline
blend stop roots converge below the fitted surface scale; mass boundary
quadrature splits at crossed surface knots; thin-material mesh-volume fuzz
controls request a chord proportional to V/A. Independent OCP integration
retains its accuracy limits while budgeting for knot cells and integrating
torus/curved-planar trims. Eleven independent analytic OCP controls pass.

Showcase foundations: constant and variable free-form closed rims dispatch to
the appropriate rolling solver. The organic loft accepts the [1,2] end blend;
hollowing first (1.4, open end) and then blending also passes. Hollowing after
the blend still reports a collapsed face; this is not a constant-thickness
blend-offset solution. The five collector exterior sphere/pipe junctions
blend at 1.2 in one solid. Internal bore network blending remains in progress.

Bounded NURBS charts and an alternate-chart singular retry allow all 32
lofted rotor blades to fuse to the hub in forward order. A guarded full
Newton Hessian improves off-surface spline projection. Allowing one-sided
parameter speeds at intersection chart joins reduces a saved single-root
blend from about 18.5 s to 4.2 s, without changing the fit tolerance. A single
root passes tangency/mesh checks. The full 0.1 root batch returns one solid,
but mesh/independent export validation remains open. At 0.4 neighboring root
contact curves physically cross; overlapping blends are not claimed supported.

Validation at cd13ca0: fmt, strict default/all-feature clippy, 822 Rust tests,
51 Python referee tests; 536/536 fresh offline cases (seed 20270617), plus
536/536 at the prior candidate seed 20270616. All 197 recent and 1,243 historical
cached native count/strict/calibrated flags are unchanged. These controls do
not establish a native parity gain. Candidate gate failures were fixed and
preserved as diagnostics; only gates-03/validation-03 are the passing full
Rust run. A partial shape run with the wrong Python interpreter is excluded;
the complete retries used the venv path with OCP and NumPy.

Evidence: .referee/soak-fixes/final-03 (source/binary manifest, frozen pins,
replays, cached parity tables, fresh JSONL streams), referee-final*.json and
.referee/showcase-fixes. No Onshape requests, credentials or trial changes.
The Python package milestone was rebased into main without changing validated
kernel source hashes. New builds now use the shared lock with four jobs, as
requested for the concurrent sheet and import sessions; free disk >110 GiB.

## Closed curved junctions and exchange · 2026-12-16

Periodic mesh seams now follow clear diagonal passages between trims instead
of rejecting a route from angular bounds alone. A slotted sleeve regression
fails on the isolated baseline and passes on the candidate. The new offline
slotted_sleeve family covers count, lean, scale and pose: 32 geometry/XT
controls and four independent STEP exchanges pass.

Rolling fits now reparameterize intersection charts with monotone cubic maps
that give matching endpoint speeds. C1 joins replace the earlier C0 speed
optimization; strict XT continuity checks remain in force. NURBS normals use
a dimensionless Jacobian test, including normalized parameter domains, so
small regular patches survive mm-to-m exchange while true poles remain
singular. Separate baseline builds confirm both the seam and normal failures.

All 32 cambered blades fuse and accept 0.1 mm root blends into one material
region. Native check, a closed 959,818-triangle mesh, strict XT round-trip and
STEP round-trip pass. Mesh generation takes 1.56 s. Native STEP read takes
2.27 s; volume, area and centroid agree with XT after unit conversion. The
original full root batch takes 108.2 s; repeated whole-body validation is the
largest sampled cost. A 0.4 mm radius makes neighboring contact trims cross
and is rejected. This is not support for overlapping cap/setback networks.

STEP export now supplies exact linear UV traces for NURBS isoparametric
boundaries and tolerance-checked companions on other spline supports. The
full rotor exports 128 pcurves in 2.59 s and reads back natively in 2.26 s.
A single rounded blade junction imports into OCP in 0.84 s and passes its
solid-validity check. Full-rotor OCP transfer still reaches a 180 s timeout;
its profile spends time intersecting dense 2D trim curves. Independent full
rotor exchange is explicitly unresolved. Timings are local observations
under concurrent session load, not controlled throughput comparisons.

The first integrated candidate passes fmt, strict default/all-feature clippy,
837 Rust tests and 51 Python referee tests. Nine saved geometry/exchange
replays pass; all 1,440 cached native count/strict/calibrated flags remain
unchanged. All 544 fresh offline cases pass (seed 20270621). These controls
establish no native parity gain. Evidence: .referee/soak-fixes/{gates-06.log,
validation-06.log,final-06} and .referee/showcase-fixes. Earlier gates-04
(pole regression) and gates-05 (test type ambiguity) are failed candidates,
not successful full checks. Onshape remains held; no native calls or trial
asset changes. Internal collector networks and more general corner/cap
blends remain open with this kernel session.

The subsequent closed-ring batch optimization checks the three changed face
outlines immediately and validates the whole body before return. It preserves
the oversized-root rejection. On the complete 32-root probe, batch and serial
results compare exactly using the same source and input; measured blend time
falls from 101.66 s to 73.70 s (27.5%). The current mesh has 965,246 triangles,
is closed and takes 1.56 s. XT read is 1.86 s and STEP read 2.28 s; full native
volume/area/centroid comparisons pass. The first deferred-check prototype is
rejected because it changed overflow behavior; its logs and source remain
cached. Comparing its adaptive control net directly with an older build was
also not a passing geometry-equivalence control. Current-source exact batch
versus serial comparison is the accepted control.

An additional collector diagnostic tests every one of the 12 internal bore
edges separately at radii 0.1, 0.2, 0.4 and 0.8 mm: all 48 pass. The connected
12-edge request is still unsupported at all four radii. This isolates shared
curved-vertex transitions as remaining work; external-first scope remains.

Final integration through 03975fe includes the curved-sheet milestone 5fcaa5e:
fmt, both strict clippy modes, 849 Rust tests and 51 Python referee tests pass.
All nine saved replays, 544 fresh offline cases (seed 20270622) and unchanged
flags for 1,440 cached native cases pass. Passing evidence is gates-08,
validation-08, final-08 and showcase-fixes/milestone08-final-assets.json;
all earlier failed prototypes remain excluded. No Onshape requests or trial
changes. Shared build lock, four jobs and >99 GiB free throughout this finish.

### 2026-12-16 · Curved root-blend performance

Profiled the full 32-blade root batch with local macOS sampling. Repeated
baseline: 78.90 s under sampling (73.70 s previous unprofiled run), with
94–96% of samples in adaptive rolling-surface fitting. Revisited stations
repeated two support projections and computed unused second rail derivatives.
Reuse the existing joint signed-distance/normal query, request first rail
derivatives only, and memoize identical station parameters. This reduced
blend time to 9.15 s, repeated at 8.40 s. The next profile showed roughly
39% in immediate trim checks resampling unchanged intersection curves.
A transaction-local cache now reuses those exact polylines and invalidates
both changed edges before every prefix check. Final 32-root time: 6.096 s
(12.1x versus 73.70 s). No fitting tolerances or validation checks relaxed.

Each measured candidate compares exactly to the published rotor-batch08 XT
geometry; all retain the same closed 965,246-triangle mesh. The 0.4 mm overlap
regression still rejects the batch, while 0.1 mm batch equals sequential
blending. Evidence: .referee/fillet-perf/baseline09, queries09 and queries10;
source, binary hashes, sample profiles and logs retained. Reproducer:
`cargo run --release -p openkernel-bench --example fillet_network_perf -- 32`.
Fusion and meshing times are reported separately; the six-second number is
only the root-blend operation.

Integrated sheets 37104f6. Gates-10 passes fmt, strict default/all-feature
clippy and all 856 workspace Rust tests. Earlier query-cache candidate also
passed 51 Python referee tests, nine saved replays, 544 fresh controls (seed
20270623) and all 1,440 cached native flags unchanged. Final candidate's
frozen replay/fuzz run is in progress under final-10. No Onshape calls.

### 2026-12-16 · Curved vertex networks and accurate spherical-hole STEP trims

`blend_edges` now handles complete regular trivalent curved-support networks
at a common radius. Three signed offset supports determine each shared ball;
shortened rolling strips meet that ball along circular arcs and a spherical
cap closes the vertex. Contact distance/tangency, forward motion, trim loops
and complete topology are checked. Failed transactions leave the input intact.
Rebuilding retains attributes/groups with split policies and unchanged local
tolerances. Mixed curved corners, incomplete networks and higher-valence
junctions remain outside this new path; planar constructions retain theirs.

The five-way collector now combines five external 1.2 mm junction fillets,
twelve internal 0.4 mm bore fillets and eight vertex caps in one solid:
42 faces, 69 edges, 24 vertices, closed 21,418-triangle mesh at the probe's
0.05/0.15 faceting settings. The internal network takes about 20 ms. Convex
sphere corners, concave pipe unions, unequal bores, scale/rotation/reflection,
metadata and radius overflow have regressions. Native XT and STEP roundtrips
preserve topology and mass. Final artifacts and reproducer are under
.referee/network-caps/production07; use collector-0.4-mm.step for actual mm
units. The unqualified STEP files retain metres for numerical referee work.

Intersection chart-speed discontinuities initially made unequal-bore strips
expensive to fit and integrate. Sharing the ring roller's monotone C1 rail
parameterization reduced this blend from 1.98 s to 0.080 s and its mesh from
195,876 to 21,932 triangles. STEP transfer changed from a multi-minute stall
to approximately six seconds. Ring performance remains 6.27 s for 32 roots.
The old rotor and queries09/10/11 XT files are byte-identical (SHA-256
f90b08660b30bff66656a061f7f0e172224eb206ef69fe19674eb1fb5bb046de), proving
that the performance changes retain the geometry, knots and control nets.

Independent checking found a separate export issue: absent UV traces let
OCCT approximate oblique circles around spherical holes with gaps up to
0.00377 model units. The writer now supplies checked traces for non-winding
rings as well as winding rings, on faces with any number of holes. Regular
near-pole traces can refine further without relaxing the error threshold.
Dense two-scale tests cover both directions and both offsets; an export
regression checks the four oblique holes of a six-hole sphere. The aligned
latitude circles remain exact without additional pcurves.

With that fix, OCCT accepts the full collector and reports volume
40113.712300459345 versus native 40113.712300831314 (9.3e-12 relative).
The unequal-bore result is also valid: 11776.849862774441 versus native
11776.849863185913 (3.5e-11 relative). A separately constructed OCCT baseline
agrees with native volume to 1.3e-11 relative. No native mass algorithm was
changed for this export issue. Original failing STEP files and profiles are
retained under prototype02/production06, alongside corrected production07.

Validation before the final sheet integration: all 879 Rust tests, both
strict clippy modes, fmt, 51 referee Python tests, nine saved replays and
544 fresh offline cases (seed 20270624) pass; all 1,440 cached native flags
remain unchanged. Another 96 fresh network controls (20270625) pass topology,
G1 contacts, closed meshes and XT; maximum blend time is 0.077 s. Six of
those inputs were re-exported with the new writer: all are OCCT-valid and
the worst relative volume difference is 9.55e-9. Evidence and hashes are in
.referee/network-caps/fuzz-20270625. The performance-only final-10 launcher
was stopped while waiting for the lock; final-11 supersedes that replay.
No Onshape calls or native-parity improvement are claimed.

Final integrated gate-12: fmt, strict default/all-feature clippy and all 889
workspace Rust tests pass on sheets 12aab4e plus the three kernel commits.
Shared build lock, four jobs; 97 GiB remains free.

### Variable caps and explicit network setbacks (December 16)

`blend_variable_network` assigns consistent endpoint radii to complete
trivalent networks. A quintic radius law measured in original-rail arc length
joins the spherical caps with zero first and second radius derivatives.
`blend_setback_network` accepts nominal per-edge radii and a transition
length: shared caps use the largest incident radius and each strip returns
to its own nominal radius after the specified setback. Overlapping
transitions, singular envelopes and invalid contact trims reject the whole
operation. Inputs and metadata follow the existing transactional policy.
These APIs support planar and curved supports, all-convex or all-concave
vertices. Mixed-convexity corners and higher-valence caps remain unsupported.

The varying-radius strip is the characteristic circle of the moving balls,
whose centre is displaced from the ball centre; a great-circle interpolation
would lose support tangency. A fresh unequal-bore fuzz failure also exposed
parameter-chart contamination in estimated rail acceleration. Solving for
geometric curvature from both support surfaces removes it. Analytic support
curvatures and rational NURBS second partials have an independent normal-
variation check. Regression coverage includes convex/concave caps, cube and
four-sphere networks, radius validation, overflow rejection, a saved unequal-
bore chart failure, and variable/setback STEP round trips.

Frozen seed 20270626 contains 240 cases and 12 original failures. Every case
passes with the corrected build; another 240 new cases (20270627, wider radius
range) also passes topology, sampled G1 contacts, closed mesh, expected mass
direction and XT equality. Maximum blend time is 0.204 s. Ten representative
STEP exports are independently OCCT-valid; largest relative volume difference
is 6.95e-9. Original and repaired pins, plans, source snapshots and outputs are
under .referee/network-caps/variable-20270626, variable-20270626-replay02 and
variable-20270627. These are synthetic offline controls, not native parity
measurements. No Onshape requests were made.

Final gate-13 passes fmt, both strict clippy configurations and all 896 Rust
workspace tests. Final-13 passes nine saved regressions and 51 referee Python
tests; all 1,440 cached native comparison flags are unchanged. Build and
replay pins/manifests remain in .referee/soak-fixes/final-13. Shared build
lock, four jobs, 96 GiB free; no Onshape calls before the 12:57 Pacific hold.


### Mixed corners and higher-valence caps (December 16)

Mixed trivalent corners now stage the odd-convexity edges and continue the
remaining rolling strips across their new G1 seams. This supports both convex
and complementary cavity configurations. Complete convex polyhedral networks
also support vertices of valence four and above: inward offset planes form a
core whose non-simple vertices can split, and the core skeleton determines the
new strips and caps. Original support planes, entity descendants and groups
are retained. Compatible curved higher-valence vertices share a tangent ball.
Variable-radius and setback networks can cross existing smooth blend seams.

This is not general support for every mixed or higher-valence network. Mixed
vertices of valence four or above, conflicting mixed-corner staging, and
curved corners requiring a split offset topology remain unsupported. Constant
uniform network radii use the new mixed/polyhedral handling; nonconstant mixed
networks require the primary mixed edge to have already been rounded. Core
face collapse, singular envelopes and failed contact checks reject the whole
operation without mutating the input. Exact mode remains the default.

Fresh synthetic fuzz exposed three general numerical problems. Prepared
rational-surface derivatives now contract in a local frame, removing narrow-
strip mass integration timeouts without changing quadrature tolerances.
Single-winding noncircular spherical caps use a polar disk chart, avoiding
false pole seams. Rolling strips use a small one-sided continuation through
bounded-support projection layers and smooth shared-section corrections;
continuation spans scale with the local radius-law span, including very short
setbacks. Contact-distance and G1 acceptance remain unchanged, with additional
checks near continuation boundaries and between adjacent strips. Analytic
circle fits receive a radius-scaled budget while spline rails retain their
existing adaptive fit budget and runtime behavior.

All 1,024 cases pass on the final pin: 768 replays from seeds 20270628–30 and
256 fresh cases from seed 20270631. Families include asymmetric convex
polyhedra of valence 4–12, mixed positive/complementary cavity corners and
variable/setback continuations, under scale, rotation and reflection. Checks
cover topology, one solid, closed mesh, sampled G1 contacts, mass direction
and XT equality. Maximum blend time is 0.058 s; maximum complete case time
is 1.992 s under concurrent validation load. Original failures and all frozen
plans, binaries, source hashes and outputs remain in .referee/network-caps;
the final directories are fuzz-20270628-replay05, fuzz-20270629-replay03,
fuzz-20270630-replay02 and fuzz-20270631. The first batch originally had 39
failures. Its two >60 s mass timeouts now complete in 33–40 ms, and its mesh
timeout completes in 115 ms. Fourteen representative STEP exports are all
independently OCCT-valid, with a worst relative volume difference of 4.28e-9.
These are offline development checks, not new Parasolid parity measurements.

Final gate-17 passes fmt, strict default/all-feature workspace clippy and all
934 Rust workspace tests. Validation logs remain in .referee/soak-fixes.
Builds use the shared Cargo lock with four jobs; more than 90 GiB remains free.
No Onshape calls, credential reads, trial edits or scoring changes were made.
Final-17 also passes nine saved overnight replays and 51 referee Python tests;
all 1,440 cached native comparison flags are unchanged. Frozen replay pins
and source manifests are retained in .referee/soak-fixes/final-17.

### Measured Trial 02 subset: offline attribution, December 16

Amy prohibited further Onshape requests and reserved the untouched 134 cases
for a later holdout. Only the already measured 128-case subset was examined.
Its original fresh score remains 94/128 strict and 121/128 calibrated for the
optional estimate. This audit is cached development analysis, not another
fresh evaluation, and reports no improvement.

`subset_audit.py` attributes failures using the scorer's four checks:
combined solid/face counts, volume, area and centroid. The 34 strict misses
are 23 centroid-only, four volume+centroid, six volume+area+centroid and one
area+centroid. All 128 solid/face counts match. Twenty-one of the 34 also
fail the native transformed self-comparison at strict limits; sixteen of the
23 centroid-only misses do. This does not excuse any benchmark failure.

The seven calibrated misses are two barrels and one race (volume+area),
two optics and one perfs (area), and one shade (volume+area+centroid). All
seven pass the separate sampled boundary check. Generating-section controls
independently integrate the rational barrel meridian and use analytic sphere
and oblique-hole integrals. At two integration resolutions, local analytic
volume/area agrees within 2.95e-15 relative and centroid within 2.20e-17 m;
all control convergence differences are below 1e-12. The native readings
instead differ by roughly 1e-7 relative. The shade also fails native calibrated
self-consistency. These observations support investigating numerical
measurement approximation; they do not establish that native geometry is
exact or rule out unsampled deviations.

There is no demonstrated count/merge/sliver defect in these 34 misses. Changing
geometric tolerances, suppressing faces or introducing fitted per-generator
mass corrections would not be justified by this evidence. Exact geometry,
compatibility mode, optional estimator and frozen calibration are unchanged.
No kernel change or additional ~97% claim is made. Native self-consistency
on this particular subset is 127/128 calibrated, not a guaranteed 97% ceiling.

The two remaining forward-boundary misses are near-aligned `fuse` cases
(667.5 and 229.4 nm); both match mass/count criteria and all cached reverse
points to numerical precision. Cached forward results store only the maximum,
so they do not identify which supplied probe or native face is responsible.
They remain unresolved, separately from the seven mass/centroid misses.

Reproduce without credentials or network:

```
.referee/venv/bin/python -B onshape-referee/subset_audit.py \
  onshape-referee/subsets/trial-02-subset-01.plan.json \
  onshape-referee/subsets/trial-02-subset-01-resume.jsonl \
  /tmp/trial-02-audit.json
```

Committed evidence is `onshape-referee/subsets/trial-02-subset-01.audit.json`.
Regression checks protect observable attribution, fixed calibration, the
128-case denominator and independent convergence on all seven calibrated
misses. No remaining-holdout cases were generated, replayed or evaluated.
The remaining holdout should stay reserved: no general corrective rule has
yet been validated. Additional online diagnostics require Amy's authorization.

### Experimental measurement backend and boundary targets

The measured128 supports fitting a hypothesis, not identifying a vendor
algorithm. Three generic candidates were tested: coarse-mesh integration
residuals, surface-class flux/area moments, and both. Entire generators were
withheld across five deterministic validation folds. The best fitted mesh
candidate scores122/128 calibrated on its training population but118/128 in
grouped validation, versus the existing121/128. It is not holdout-ready and
is not promoted. `BooleanMode::measure_with_mesh` now exposes explicit global
coefficients for experiments only; `measure()` and exact defaults remain
unchanged. See onshape-referee/measurement-model/README.md for full protocol,
all rejected candidates, predictions and reproduction commands.

The two forward fuse discrepancies reproduce locally when stored tolerant
vertices are excluded from the distance target. The probes coincide with
cached native vertices within0.1nm request rounding, while both systems'
face/trim residuals agree to 2e-15m. New `Probe::nearest_trim` measures that
surface/trim target; existing nearest-point queries still include stored
tolerant vertices. No geometry was altered. Frozen boundary score126/128
remains unchanged; finite samples still do not establish full equivalence.
No Onshape calls and no use of the remaining134 holdout cases.

Final gate 18 passes fmt, strict default/all-feature clippy and 937 workspace
Rust tests ; 56 referee tests pass. The compiled experimental API reproduces
all 128 prototype readings within 1.27e-29 absolute and scores94 strict/122
calibrated on fitted seen data. This is not a fresh score and does not replace
frozen94/121 or the weaker grouped-validation93/118. Both native face-distance
residuals are reproduced by the compiled trim query. Evidence and coefficients
are committed under onshape-referee/measurement-model; binaries and logs are
retained under .referee/measurement-model and .referee/soak-fixes/validation-18.log.
Shared build lock, four jobs, >59 GiB free. No holdout evaluation recommended.

### 2026-12-16 · Compact, smooth STEP parameter traces

Full synthetic32-root blisk exchange now completes in 4.42 s for writing plus
independent OCCT transfer (five alternating release runs, range4.40–4.70 s).
All five candidate transfers contain one valid solid; all five baseline
transfers hit30 s. Two exploratory old-format transfers exceeded120 s.
Censored baselines are not completion times or a precise speedup ratio.
The STEP file shrinks54.6→39.3 MB. Writer-only timing ranges overlap; this is
an end-to-end exchange improvement.

Profiles isolate dense2D trim intersections. General quintic Hermite trace
fitting now spans redundant master knots, validates every original span at
unchanged tolerance, stays inside non-clamped masters' valid domains and
preserves C1 joins. Source support surfaces/master curves remain unchanged.
Controls cover redundant knots, tiny local features, non-clamped splines and
closed rational traces in both directions and at two scales. No model-space
geometry simplification or per-part dispatch was introduced.

Native full-blisk STEP mass roundtrip agrees within1e-12 relative. Independent
OCCT integration agrees in volume to7.1e-12 and area to2.6e-11 relative.
Timings, hashes, limits and reproducible synthetic fixture driver are under
crates/bench/results/step-traces-20261216 and examples/blisk_exchange.rs.
Raw profiles, rejected candidates and receipts remain in .referee/export-perf.
No Onshape calls; exact modeling/default measurements and holdout untouched.

Gate20 on integrated import base e5b08a3 passes fmt, both strict clippy modes
and all942 workspace tests. Four extra curved-network exchanges pass native
and independent OCCT checks (worst relative volume5.7e-12). The checked-in
blisk generator reproduces the pinned input byte-for-byte.

## Split convex spherical corners and short circular Boolean cuts

Exact spherical-support intersections now admit higher-valence corners whose
inward offset splits into multiple rolling-ball centres. The offset core keeps
its real topology; exact walls are restored before strips and caps are built.
Caller resolution, coordinate bounds and split attribute ownership are retained;
collapse/overflow remains transactional. All original edges must be selected.
Other support classes and arbitrary mixed-convexity4+ vertices remain open.

Offline fuzzing exposed and repaired a short-edge fractional-overrun guard,
chart selection that wrongly considered unused circle portions, and Boolean
region grouping that merged short spherical cuts through coarse UV chords.
Circular sphere trims now classify sides from real arcs and vertex sectors.
Physical containment, topology and contact tolerances are unchanged.

The two initial128-case seeds each passed126/128 on first encounter; repaired
replays pass256/256. A later64-case seed passes64/64 on first evaluation. All10
selected independent OCCT exchanges are valid; worst relative volume/area
errors6.08e-9/5.57e-9. These are synthetic offline controls, not Onshape parity.
Plans, failures, repaired results and reproduction driver:
[split-corner evidence](crates/bench/results/curved-splits-20261216/README.md).
No Onshape requests or measurement tuning were performed.


## Multi-face rolling stops, non-spherical split cores and imported Booleans

A single rolling strip can now stop on an ordered fan of faces at a mixed
four-way corner. Contact vertices and trims split at stopping-face transitions;
metadata follows the new entities. Neighbouring edges cannot reverse or run
past their other endpoint. General-body isolated vertices are preserved when
unrelated, and shared ownership that would consume one is rejected without a
panic. Convex closed cylindrical/spherical networks can use a split inward
core; artificial construction caps must disappear and every retained support
must match an original offset wall. Exact supports and caller tolerance remain.

The original regressions cover 42 blend/ownership constructions and 12 singular
spline-pole walks. Five rounded split networks pass native XT/STEP readback and
local OCCT validity; maximum relative volume difference is about 2.4e-8.

A frozen random 12-file selection from the cached 512-file import corpus uses
two bounds-relative tools and three Boolean operations per first placed solid:
72 operations. Unique pole traversal improves accepted results from 58/72 to
61/72 with no losses. Acceptance checks native topology and volume bounds;
this is neither independent Boolean accuracy certification nor Parasolid parity.
All 12 inputs load and all 72 operations are attempted. The initial probe's
assembly/empty-result setup defects are preserved separately in the evidence.

Whole arbitrary mixed 4+ networks remain open, including stop-face consumption
and interactions between successive fitted strips. One six-cylinder inward
core still encounters an intersection singularity. The imported Boolean replay
leaves 11 failures: two tolerant-edge reconstructions and nine surface-intersection
singularities. No tolerances, selection or acceptance limits were relaxed.
See [general-corner and import evidence](crates/bench/results/general-corners-20261216/README.md)
for frozen plans, receipts, source pins and validation. No Onshape calls.

## Periodic and thin trace recovery · 2026-12-16

Geometry milestone `e3d2a3c`, published in `ecbe360`, fixes the six-cylinder
intersection/rounding failure by unwrapping periodic window exits. Tangent
agreement prevents premature closure of thin loops; nearest-interval projection
keeps queries on the correct branch and canonicalizes the periodic seam.
The expanded45 corner controls,12 seam exits and48 thin-loop scale/pose
controls pass. Full gates:1028 release all-feature workspace tests,fmt,strict
default/all-feature Clippy.

The final frozen replay passes9/9 convex fan checks (six cylinders and all
cylinder/alternating-support fans at valences7–10), with valid topology, closed
meshes, XT comparisons and STEP readbacks. Local OCCT accepts9/9 exported
solids; largest relative volume difference6.20e-11. The exploratory thin-loop
family improves6/16 to12/16; four radius-ratio10000 inputs remain singular.
[Source pins and receipts](crates/bench/results/trace-recovery-20261216/README.md)
retain the initial seam-parameter regression caught and fixed during full
validation. These are offline geometry checks, not new Parasolid parity.
No Onshape calls. Experimental imported-Boolean and arbitrary mixed-convexity
network work is separate from this published milestone.

## Imported Boolean recovery · 2026-12-16

General fixes preserve directed tolerant seam charts, widen analytic trace
windows beyond declared rim uncertainty, retain unmatched cuts in tolerance
bands, and classify curved spherical loops without assigning an independent
region to a canceling seam. Exact mode and caller tolerances remain unchanged.
Source milestones `c327f27` and `17b643f` add five tests with66 original
scale/pose/shape controls. Combined validation with published import/sheet
changes passes1055 release all-feature workspace tests,fmt and strict
Clippy with both default and all features.

The same frozen12-file ×2-tool ×3-operation replay now passes72/72 versus61/72:
all eleven original failures recovered,zero losses,no exclusions or time-limit
changes. The final combined executable retains every recorded input/result
field from the earlier candidate. Independent OCCT references for all eleven
recovered operations are valid; maximum relative volume difference9.473e-6.
Comparison uses original cached imports versus native healed imports and
identical exact tools. Final reference reuse checks all four tool STEP hashes;
it is not a second fresh OCCT run. Native result STEP readback remains blocked
for some tolerant-edge/vertex representations. These are offline development
robustness results,not new Parasolid parity or holdout measurements.

[Plans,source pins,all72 results,gates and independent evidence](crates/bench/results/import-boolean-recovery-20261216/README.md)
are retained. Arbitrary mixed4+ fillet networks and overlaps below edge
uncertainty remain separate open frontiers. No Onshape calls.

## Mixed spherical four-way networks · 2026-12-16

Constant-radius circular rolls between spherical walls now retain their exact
rolling torus, with the existing fitted trims and geometric acceptance checks.
Mixed corners stage the smaller convexity group; balanced corners can try the
opposite order with unchanged guards. Identical-carrier rail inheritance allows
extended edges only with resolvable common arc length. Monotone parallel
sections are selected before projecting endpoints, keeping one station map.

Source `cb24f0e` passes 1,074 release all-feature workspace tests, formatting
and both strict Clippy configurations after integrating the published sheet
and import milestones. New controls cover 15 complete four-way networks,
two transactional rejections, 24 analytic offset configurations and 60 rail
matches. Contact checks include both fitted and analytic rolling supports.

The frozen offline development family passes 15/27; all 27 cases are retained,
with 12 explicit failures and no timeouts or exclusions. Every accepted shape
has four active walls, even where six input spheres reduce to four walls.
All 15 native STEP exports are valid single solids in local OCCT; maximum
relative readback volume difference is 5.55e-10. This is exchange validation,
not equality to an independently constructed fillet or Parasolid parity.

True five-/six-way stopping-face consumption, asymmetric four-way seam
continuation and arbitrary non-spherical mixed networks remain open. An
endpoint seed experiment did not help; forced parallel sections produced
incorrectly oriented loops and were discarded. No topology, G1 or overflow
guard was relaxed. No Onshape calls.

[Plans, all results, source pins and independent checks](crates/bench/results/mixed-four-way-20261216/README.md)
include the original three-case rejection baseline and the unresolved examples.

The final combined integration replay also retains all 72/72 imported Boolean
successes using the unchanged frozen plan and deadline. Only timing and
last-bit volume rounding on one input differ from the prior accepted result.
This does not rerun or relabel the earlier independent OCCT references.
