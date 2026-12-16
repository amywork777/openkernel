# Geometry and exchange referees

## Which referee to use

Use the [strict and calibrated scores](NOISE.md), [native holdouts](PRECISION.md) and [original sweep](PARITY.md) as the
primary behavior reference for Parasolid compatibility. Replay the cached measurements
before considering new requests. Use local Open CASCADE and independent
geometry for secondary checks, exact mode and STEP readback. The
December 15 precision round used 62 of the 150 approved calls. All 62 evaluated
synthetic inputs on one account and were cached. The subsequent
[noise round](NOISE.md) attempted five evaluations.
Four completed and the fifth returned HTTP 429. The remaining header
is zero. The local retry checkpoint is 2026-12-16 20:56:42.139486 UTC.
Keep evaluation on hold until the window is verified. The replay tools
run offline.

## Onshape annual budget · estimated 2026-12-14 Pacific

| Account | Estimated starting usage | Subsequent charged or uncertain | Annual remaining (estimate) | Last X-Rate-Limit-Remaining | Assumed reset |
|---|---:|---:|---:|---:|---|
| Onshape Free | 1038 | 103 | 1359 | 100 | 2027-12-14 |

Endpoint holds (remaining): create=200, evaluate=100

The 2,500-call allowance includes a 300-call reserve. The starting
estimate uses the 15 earlier live tables below. Budget 13 requests
per translation (upload, up to seven polls, two measurements, one
refinement and two export requests) for 52 logged inputs and seven
additional exploratory translations. Add 32 native builds, two setup
requests per table and one wall check. That gives 830 requests, padded
by 25% and rounded up to 1,038. The seven extra translations are an
allowance for early sphere trials and separate cone checks. The account
page was unavailable. Reconcile this estimate when an account reading
is available. No probe request is made.

[Onshape's usage rules](https://onshape-public.github.io/docs/auth/limits/)
distinguish endpoint limits from annual usage. Track the last supplied
header separately. Before each request, including polls, redirects and
retries, reserve a call. Count 2xx, 3xx and lost responses. Refund known
4xx and 5xx responses. Stop globally at 300 estimated annual calls
remaining or on HTTP 402. The [remaining header](https://onshape-public.github.io/docs/api-adv/errors/)
is per endpoint. At 300 or below, hold that endpoint even after a
different endpoint returns a higher value. Unknown scopes stay blocked
when there is a hold. Reconcile holds under lock after verifying reset.
The assumed reset requires verification before spending a new allocation.
To reconcile, under exclusive access replace the starting usage with
the account reading, zero subsequent charges, set annual remaining to
2,500 minus that reading and correct the reset date.

## Local OCCT · 2026-12-14

Run from the repository root with Python 3.12. Install binary wheels
only. The harness uses OCCT through public runtime calls as a black box.
No account, API keys or network calls are involved in comparisons.

```sh
cargo build --locked -p openkernel-step --example referee
python3.12 -m venv .referee/venv
.referee/venv/bin/python -m pip install -r onshape-referee/requirements-occt.txt
.referee/venv/bin/python -B onshape-referee/occt.py
```

Add `--case union` to select a fixture. The default is AP214. Run again
with `--schema ap242` for the AP242 subset. Both directions check the
file schema, including cached OCCT exports. CI exercises both choices.
For a smaller local installation, the binary `cadquery-ocp-novtk==8.0.1.1.0`
wheel can replace `cadquery-ocp` in a separate environment. The cache
distinguishes the two distributions and the two schemas.

Each case independently builds
a solid in OCCT, reads OpenKernel's STEP and sends the independent
OCCT build back through the Rust STEP reader. The spline
cylinder uses a circular cylinder as the independent control. Boolean
controls use OCCT cut, common and fuse. Each route requires a valid
single solid and compares volume, area, centre and centroidal inertia
at unit density in SI units. The mass integration tolerance in OCCT
is 1e-14. At 1e-11, the two rounded and chamfered cylinder readbacks
showed about 1.5e-7 relative inertia error. Tighter integration brought
both below 7e-11 without changing the acceptance threshold of 1e-8.

All 69 checks passed with cadquery-ocp 8.0.1.1.0. Raw OCCT counts
include seams and degenerate edges. Face counts must match exactly.
The expected extra edges and vertices are explicit per case in
`occt.py`. The native rounded block has eight degenerate edges, confirmed
by querying each edge. Its STEP import has none. Raw numerical results
are cached in `.referee/occt` by version, harness and construction or
file digest. Every run compares with the current local model.

| Fixture | Route | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| sphere | build | 1/3/2 | +1.69e-21 | +8.67e-19 | 1.71e-18 | 4.52e-15 | pass |
| sphere | step | 1/3/2 | +1.69e-21 | +8.67e-19 | 1.68e-18 | 4.61e-15 | pass |
| block | build | 6/12/8 | -6.78e-21 | +0 | 5.26e-18 | 6.28e-16 | pass |
| block | step | 6/12/8 | -3.39e-21 | +0 | 5.17e-18 | 7.26e-16 | pass |
| cylinder | build | 3/3/2 | +0 | +2.17e-18 | 6.23e-18 | 3.01e-14 | pass |
| cylinder | step | 3/3/2 | +3.39e-21 | +2.17e-18 | 6.01e-18 | 3.06e-14 | pass |
| cone | build | 3/3/2 | +3.39e-21 | -1.73e-18 | 2.06e-18 | 1.06e-13 | pass |
| cone | step | 3/3/2 | -3.39e-21 | -1.73e-18 | 5.07e-18 | 1.07e-13 | pass |
| sector | build | 5/9/6 | +1.69e-21 | +4.34e-19 | 4.67e-18 | 5.59e-14 | pass |
| sector | step | 5/9/6 | +1.69e-21 | +0 | 3.58e-18 | 5.58e-14 | pass |
| tilted | build | 2/3/2 | +1.69e-21 | +6.51e-19 | 5.28e-18 | 4.85e-14 | pass |
| tilted | step | 2/3/2 | +1.69e-21 | +2.17e-19 | 5.82e-18 | 4.91e-14 | pass |
| bore | build | 7/15/10 | +0 | +8.67e-19 | 3.18e-18 | 7.87e-16 | pass |
| bore | step | 7/15/10 | +3.39e-21 | +8.67e-19 | 4.17e-18 | 7.86e-16 | pass |
| chamfer | build | 5/7/4 | +1.36e-20 | -1.73e-18 | 4.85e-18 | 1.23e-13 | pass |
| chamfer | step | 5/7/4 | +0 | -8.67e-19 | 1.5e-15 | 6.87e-11 | pass |
| rounded | build | 26/56/24 | +0 | -1.73e-18 | 5.69e-18 | 4.78e-16 | pass |
| rounded | step | 26/48/24 | +7.65e-14 | +1.34e-11 | 2.78e-18 | 4.93e-09 | pass |
| shell | build | 2/6/4 | -1.69e-20 | -1.73e-18 | 7.88e-18 | 5.82e-15 | pass |
| shell | step | 2/6/4 | -2.03e-20 | -1.73e-18 | 1.14e-17 | 4.57e-15 | pass |
| union | build | 2/5/3 | +0 | -3.47e-18 | 5.94e-18 | 2.93e-14 | pass |
| union | step | 2/5/3 | +1.36e-20 | +0 | 2.87e-18 | 2.93e-14 | pass |
| rims | build | 5/7/4 | -2.03e-20 | -6.07e-18 | 7.54e-18 | 1.22e-13 | pass |
| rims | step | 5/7/4 | -2.71e-20 | -5.2e-18 | 1.49e-15 | 6.76e-11 | pass |
| offset | build | 3/3/2 | -6.78e-21 | -3.47e-18 | 5.57e-19 | 1.06e-13 | pass |
| offset | step | 3/3/2 | +6.78e-21 | -2.6e-18 | 7.18e-18 | 1.07e-13 | pass |
| lens | build | 2/5/3 | +1.1e-20 | +1.73e-18 | 6.36e-18 | 8.92e-14 | pass |
| lens | step | 2/5/3 | -3.39e-21 | -4.34e-19 | 4.99e-18 | 8.88e-14 | pass |
| torus | build | 1/2/1 | -3.22e-20 | -8.67e-19 | 3.22e-17 | 1.41e-13 | pass |
| torus | step | 1/2/1 | -2.88e-20 | -8.67e-19 | 2.51e-17 | 1.41e-13 | pass |
| spline | build | 3/3/2 | -3.39e-21 | +1.73e-18 | 5.75e-18 | 3.02e-14 | pass |
| spline | step | 3/3/2 | +3.86e-18 | +7.36e-13 | 3.08e-16 | 1.65e-13 | pass |

### Plane splits and rejoining

The half cone and hemisphere are intersections with the positive Y
half-space, crossing the apex and both poles respectively. The cylinder
is split through its axis and reunited. OCCT independently cuts and
fuses the halves and simplifies its result. Its seam adds an edge and
two vertices to the local 3/2/0. The hemisphere's native cut runs along
two meridians. The STEP import uses a single equatorial circle.

The oblique cap cuts a 20 mm sphere 10 mm from its centre along
(1, 2, 2)/3. With a world-aligned sphere OCCT accepted the file, but
measured ΔV +1.19e-10 m³, ΔA +2.79e-8 m², centre error 5.99e-7 m and
relative inertia error 8.58e-5. Changing only the exported sphere frame
to make the rim a latitude reduced those errors as shown below.
The underlying sphere and rim geometry are unchanged. No tolerances
were relaxed. Surfaces used by parameter curves retain their frames.

| Fixture | Route | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| halfcone | build | 3/5/3 | +2.12e-22 | +0 | 1.91e-17 | 2.98e-14 | pass |
| halfcone | step | 3/5/3 | +2.12e-22 | -4.34e-19 | 2.1e-17 | 2.96e-14 | pass |
| hemisphere | build | 2/4/2 | -8.47e-22 | +0 | 4.71e-17 | 4.47e-14 | pass |
| hemisphere | step | 2/3/2 | +5.08e-21 | -4.34e-19 | 4.54e-17 | 1.39e-13 | pass |
| cap | build | 2/3/2 | -1.85e-16 | +8.43e-15 | 3.44e-12 | 3.67e-09 | pass |
| cap | step | 2/3/2 | -1.85e-16 | +8.44e-15 | 3.44e-12 | 3.67e-09 | pass |
| rejoined | build | 3/3/2 | +0 | +2.17e-18 | 5.71e-18 | 3.06e-14 | pass |
| rejoined | step | 3/3/2 | +3.39e-21 | +2.17e-18 | 6.01e-18 | 3.06e-14 | pass |

### Mirrors, patterns and imprints

Reflect a 40 × 30 × 20 mm block across its end face and unite the
two halves. For the stair, repeat that original block three times at
(30, 10, 0) mm intervals. OCCT constructs the copies independently
and simplifies each fusion. For the imprint, intersect a sphere of
radius 5 mm centred at (3, −2, 23) mm with the block and split its
top face along the resulting circle. This preserves the total mass.
On each OCCT shape, require exactly one face of area 16π mm² with
centroid (3, −2, 20) mm. Its ring has one additional vertex in OCCT.

| Fixture | Route | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| imprint | build | 7/13/9 | +0 | +0 | 6.15e-18 | 8.82e-16 | pass |
| imprint | step | 7/13/9 | +0 | +0 | 6.63e-18 | 8.75e-16 | pass |
| mirror | build | 6/12/8 | -1.36e-20 | +0 | 7.15e-18 | 7.85e-16 | pass |
| mirror | step | 6/12/8 | -1.36e-20 | +0 | 7.95e-18 | 8.57e-16 | pass |
| stair | build | 14/36/24 | +1.36e-20 | -1.73e-18 | 2.09e-17 | 7.64e-16 | pass |
| stair | step | 14/36/24 | +0 | +0 | 1.43e-17 | 3.26e-16 | pass |

### Independent OCCT STEP into OpenKernel

The first reverse run passed four cases. Two solids had extra sphere
vertices. Other failures involved periodic seams, unsupported parameter
lines and rounded UV coordinates. The current reader handles all 23
outputs. The table shows counts in the **decoded OpenKernel body**.
Compare with the original OpenKernel construction, with one explicit
topology difference. The hemisphere STEP has two distinct half-circles
meeting at the poles. Retain both and require 2/2/2 instead of 2/1/0.
All other reverse counts match exactly. The returned file is cached
with its OCCT build. Each replay invokes the current Rust reader.

| Fixture | Route | OpenKernel F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| imprint | return | 7/13/8 | +1.02e-20 | +8.67e-19 | 1.11e-17 | 1.35e-15 | pass |
| mirror | return | 6/12/8 | +0 | +0 | 3.47e-18 | 4.69e-16 | pass |
| stair | return | 14/36/24 | +1.36e-20 | -3.47e-18 | 1.41e-17 | 4.57e-16 | pass |
| halfcone | return | 3/4/3 | -4.73e-19 | -1.32e-16 | 1.51e-15 | 1.39e-12 | pass |
| hemisphere | return | 2/2/2 | +1.02e-19 | +9.24e-17 | 8.21e-16 | 1.45e-13 | pass |
| cap | return | 2/1/0 | -1.82e-16 | +9.41e-15 | 3.43e-12 | 3.67e-09 | pass |
| rejoined | return | 3/2/0 | +6.78e-21 | +4.34e-19 | 3.54e-18 | 1.79e-16 | pass |
| block | return | 6/12/8 | +0 | +0 | 1.73e-18 | 3.49e-16 | pass |
| sector | return | 5/9/6 | -4.71e-18 | -9.34e-16 | 3.44e-15 | 7.76e-13 | pass |
| sphere | return | 1/0/0 | +0 | +0 | 0 | 0 | pass |
| torus | return | 1/0/0 | +0 | +0 | 0 | 0 | pass |
| cone | return | 3/2/0 | -1.5e-17 | -1.58e-15 | 4.75e-15 | 1.01e-12 | pass |
| cylinder | return | 3/2/0 | +6.78e-21 | +8.67e-19 | 3.54e-18 | 1.78e-16 | pass |
| spline | return | 3/2/0 | +3.39e-21 | +4.34e-19 | 3.56e-18 | 1.88e-16 | pass |
| offset | return | 3/2/0 | -1.95e-17 | -1.85e-15 | 5.07e-15 | 8.21e-13 | pass |
| tilted | return | 2/1/1 | -6.2e-18 | -1.63e-15 | 1.28e-14 | 3.02e-12 | pass |
| bore | return | 7/14/8 | +1.02e-20 | +3.47e-18 | 8.72e-18 | 4.53e-16 | pass |
| shell | return | 2/0/0 | +0 | +0 | 0 | 0 | pass |
| rims | return | 5/4/0 | +6.78e-21 | -2.6e-18 | 6.11e-18 | 1.77e-16 | pass |
| chamfer | return | 5/4/0 | +4.2e-19 | +1.34e-16 | 7.24e-18 | 2.28e-14 | pass |
| lens | return | 2/1/0 | +1.76e-18 | +4.12e-16 | 1.58e-18 | 4.97e-13 | pass |
| union | return | 2/1/0 | -1.78e-18 | -4.15e-16 | 1.86e-18 | 1.37e-14 | pass |
| rounded | return | 26/48/24 | -5.42e-20 | -1.13e-17 | 2.24e-17 | 1.72e-15 | pass |

## Local OCCT · straight blends beside cylinders · 2026-12-15

Two new cases, `dbar` and `rodfoot`, with cadquery-ocp 8.0.1.1.0 (Python
3.14 wheel). `dbar` is a cylinder of radius 10 mm and height 30 mm cut by
the plane x = 5 mm, with both long edges filleted at 2 mm (convex, a line
against a circle across the edge). `rodfoot` is a 40 × 40 × 10 mm plate
united with a rod of radius 10 mm along X whose axis is 4 mm above the
plate, with the two feet filleted at 2.5 mm (concave). OCCT builds each
with `BRepAlgoAPI_Cut` or `Fuse` and `BRepFilletAPI_MakeFillet` on the
straight edges along the rod. AP214 and AP242 both passed, six rows each.

| Fixture | Route | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| dbar | build | 6/12/8 | +2.54e-21 | -1.3e-18 | 6.31e-18 | 1.31e-14 | pass |
| dbar | return | 6/12/8 | +2.03e-20 | +1.56e-17 | 3.12e-17 | 2.65e-15 | pass |
| dbar | step | 6/12/8 | +2.54e-21 | -1.3e-18 | 3.68e-18 | 1.3e-14 | pass |
| rodfoot | build | 10/24/16 | -6.78e-21 | +0 | 1.47e-18 | 8.09e-16 | pass |
| rodfoot | return | 10/24/16 | -1.11e-18 | +1.01e-16 | 1.05e-15 | 8.96e-14 | pass |
| rodfoot | step | 10/24/16 | -6.78e-21 | +8.67e-19 | 2.58e-18 | 3.21e-15 | pass |

## Local OCCT · rounded rim of a rounded plate · 2026-12-15

Case `rrplate`, cadquery-ocp 8.0.1.1.0: a 40 × 30 × 10 mm plate whose
corners are rounded to 5 mm, with the eight top edges (four lines, four
arcs, a tangent chain) filleted at 2 mm. OCCT builds the profile from
lines and `GC_MakeArcOfCircle`, extrudes it with `BRepPrimAPI_MakePrism`
and fillets with `BRepFilletAPI_MakeFillet`. AP214 and AP242 both pass
(identical rows); the whole suite passed 78/78 in each schema.

| Fixture | Route | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| rrplate | build | 18/40/24 | -8.47e-21 | -1.3e-18 | 1.73e-18 | 2.88e-16 | pass |
| rrplate | return | 18/40/24 | -5.25e-20 | -9.97e-18 | 8.04e-17 | 7.69e-15 | pass |
| rrplate | step | 18/40/24 | -1.02e-20 | -1.3e-18 | 3.57e-18 | 4.66e-16 | pass |

## Local OCCT · a corner where convex and concave blends meet · 2026-12-15

Case `ellcorner`: an L-shaped prism (the square [0, 40]² mm less [20, 40]²,
30 mm tall) with the concave inner edge and the two convex top edges that
meet it at (20, 20, 30) filleted at 5 mm in one call. OpenKernel fills the
concave edge first and rounds the rim round it on a torus; OCCT's
`BRepFilletAPI_MakeFillet` on the same three edges gives the same
topology and mass values. AP214 and AP242 both pass (identical rows); the
whole suite passed 81/81 in each schema.

| Fixture | Route | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---:|---:|---:|---:|---|
| ellcorner | build | 12/28/18 | +0 | -8.67e-19 | 0 | 3.22e-16 | pass |
| ellcorner | return | 12/28/18 | -2.71e-20 | -1.65e-17 | 2.53e-17 | 7.56e-16 | pass |
| ellcorner | step | 12/28/18 | +0 | -8.67e-19 | 1.73e-18 | 2.49e-16 | pass |

## Onshape exchange history

Only synthetic fixtures generated by OpenKernel are used. Documents
are public. The black-box reference is the translated solid and the
version 12.0 Parasolid text export. The result says nothing about the
default, newer XT schema.

## Current results · 2026-12-14

Thirteen native builds passed. Twelve fixtures completed both
XT and STEP exchange. All 24 Parasolid 12 returns
passed topology, volume, area, centre and inertia checks. Of 24 direct
import measurements, 23 passed. The remaining volume and area difference
is in the service estimate of the rational cylinder, inside its reported
bounds. The strict live run still flags it. See the [spline diagnostics](#spline-diagnostics)
and the [run instructions](#running-the-referee). Earlier failed rows
below are retained to show what changed.

The thirteenth fixture, a 120° frustum sector, also passed the XT
import measurements. Onshape rate-limited its return and the STEP
request. Those checks are incomplete and excluded from the 24 returns.

## 2026-12-14 · First external checks

The 15 mm radius sphere originally returned DONE with no translated
element. A final space alone did not help. Padding the two preamble
lines and header trailer to 80 columns with stars produced a solid
with one face. This was the only change to the accepted upload.
The control STEP sphere imported on the first attempt.

OpenKernel initially rejected the return file. The internal schema
is 12006 even though the outer header announces 38101. The exported
definition records put owner flags immediately after actions and the
body uses nominal state 2. Two extra system metadata definitions are
preserved as fields. With these reader fixes, both routes returned the
expected sphere, block and cylinder topology, volume, area and centre.

REST mass properties gave volume and surface area, but no density
and no mass. The centroid was zero even for the block centred at
z = 10 mm and cylinder at z = 25 mm, including a separate per-part
query on the block. Treat the REST centroid as unavailable when
hasMass is false. The exported geometry still checks placement.

## 2026-12-14 · Live imports and Parasolid 12 returns

F/E/V are observed counts. Differences are observed minus local.
A dash means no density-based centre was available.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Result |
|---|---|---|---|---:|---:|---:|---|
| sphere | x_t | REST | 1/0/0 | +1.69e-21 | +0 | — | pass |
| sphere | x_t | return | 1/0/0 | +0 | +0 | 0 | pass |
| sphere | step | REST | 1/0/0 | +1.69e-21 | +0 | — | pass |
| sphere | step | return | 1/0/0 | +0 | +0 | 0 | pass |
| block | x_t | REST | 6/12/8 | -6.78e-21 | +0 | — | pass |
| block | x_t | return | 6/12/8 | +0 | +0 | 0 | pass |
| block | step | REST | 6/12/8 | -6.78e-21 | +0 | — | pass |
| block | step | return | 6/12/8 | +0 | +0 | 0 | pass |
| cylinder | x_t | REST | 3/2/0 | +3.39e-21 | +0 | — | pass |
| cylinder | x_t | return | 3/2/0 | +0 | +0 | 0 | pass |
| cylinder | step | REST | 3/2/0 | +3.39e-21 | +0 | — | pass |
| cylinder | step | return | 3/2/0 | +0 | +0 | 0 | pass |
| cone | x_t | import | — | — | — | — | ERROR expected one body |
| cone | step | REST | 3/2/0 | +3.39e-21 | -1.73e-18 | — | pass |
| cone | step | return | — | — | — | — | ERROR XT read failed |
| torus | x_t | REST | 1/0/0 | +0 | +3.47e-18 | — | pass |
| torus | x_t | return | 1/0/0 | +0 | +0 | 0 | pass |
| torus | step | REST | 1/0/0 | +0 | +3.47e-18 | — | pass |
| torus | step | return | 1/0/0 | +0 | +0 | 0 | pass |

## Running the referee

From the repository root, build the helper and run the offline tests.
CI checks the local model and both decoded files against all thirteen
recorded native observations. It uses no Onshape credentials.

```sh
cargo build --locked -p openkernel-step --example referee
python3 -B -m unittest discover -s onshape-referee
```

Only a missing Parasolid return or a changed XT input warrants a live
request. Both CLI entry points use the same locked cache, annual ledger
and public synthetic workspace. The case list is mandatory and limited
to three. The only accepted format is XT. Rebuild the Rust example
before a live run. Use a trusted checkout.

```sh
(set +x; set -a; source ~/.onshape.env >/dev/null 2>&1 && python3 -B onshape-referee/batch.py --live --case sector)
```

The comparison requires exact face, edge and vertex counts, relative
volume and area errors at most 1e-8 and centre distance at most 1e-8 m.
The inputs use metres. Dimensions in mm are sphere R15, block 40×30×20,
cylinder R10×50, frustum R20 to R10 over 30, and torus R30/r5.
STEP is a second route from each identical in-memory body. A discrepancy
in both routes may come from the shared model. No API timings are used
as kernel benchmarks.

## 2026-12-14 · Live imports and Parasolid 12 returns

F/E/V are observed counts. Differences are observed minus local.
A dash means no density-based centre was available.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Result |
|---|---|---|---|---:|---:|---:|---|
| cone | x_t | REST | 3/2/0 | +0 | -1.73e-18 | — | pass |
| cone | x_t | return | 3/2/0 | +0 | +0 | 1.18e-19 | pass |
| cone | step | REST | 3/2/0 | +3.39e-21 | -1.73e-18 | — | pass |
| cone | step | return | 3/2/0 | +6.78e-21 | +0 | 1.2e-18 | pass |

The second run followed the record 52 correction. With the axis pointing
towards increasing radius and the surface sense reversed, both routes
returned the expected three faces, two edges and no vertices. The
largest centre difference was 1.2e-18 m. The first table combines the
successful imports after the marker fix with the two original cone
failures. The second table uses fresh uploads.

## 2026-12-14 · Live imports and Parasolid 12 returns

F/E/V are observed counts. Differences are observed minus local.
A dash means no density-based centre was available.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Result |
|---|---|---|---|---:|---:|---:|---|
| bore | x_t | REST | 7/14/8 | -3.39e-21 | +0 | — | pass |
| bore | x_t | return | 7/14/8 | +3.39e-21 | +0 | 2.6e-18 | pass |
| bore | step | REST | 7/14/8 | -3.39e-21 | +0 | — | pass |
| bore | step | return | 7/14/8 | +6.78e-21 | +0 | 2.6e-18 | pass |
| chamfer | x_t | REST | 5/4/0 | +0 | -3.47e-18 | — | pass |
| chamfer | x_t | return | 5/4/0 | +0 | -8.67e-19 | 1.27e-19 | pass |
| chamfer | step | REST | 5/4/0 | -6.78e-21 | -5.2e-18 | — | pass |
| chamfer | step | return | 5/4/0 | +0 | -8.67e-19 | 1.35e-18 | pass |

The bore is a radius 5 mm through hole centred at (10, 5) mm in a
60 × 40 × 10 mm plate. The chamfer removes 2 mm from each rim of
a radius 20 mm cylinder 30 mm high. Both conical faces survived
both routes. These tests import the result of each operation.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash means no density-based centre was available.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Result |
|---|---|---|---|---:|---:|---:|---|
| sphere | native | build | 1/0/0 | +1.02e-20 | +8.67e-19 | 2.25e-18 | pass |
| block | native | build | 6/12/8 | -6.78e-21 | +8.67e-19 | 6.77e-18 | pass |
| cylinder | native | build | 3/2/0 | +3.39e-21 | -4.34e-19 | 3.48e-18 | pass |
| cone | native | build | 3/2/0 | +3.39e-21 | -8.67e-19 | 2.2e-18 | pass |
| bore | native | build | 7/14/8 | -3.39e-21 | +0 | 2.02e-18 | pass |
| chamfer | native | build | 5/4/0 | +0 | -3.47e-18 | 2.74e-18 | pass |
| torus | native | build | 1/0/0 | -5.08e-21 | +1.73e-18 | 6.31e-18 | pass |

Use `--format native` for independent construction. Each call evaluates a
temporary FeatureScript in the new document's empty Part Studio. The
scripts use dimensions independent of the Rust code, including
a boolean subtraction, equal-offset chamfers and a disk revolved
through 360 degrees. The REST results include counts, area and volume
plus an approximate centroid computed with density 1 kg/m³. No exchange
file is used for this comparison. The native solids are transient.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| sphere | native | build | 1/0/0 | +1.02e-20 | +8.67e-19 | 2.25e-18 | 5.48e-15 | pass |
| block | native | build | 6/12/8 | -6.78e-21 | +8.67e-19 | 6.26e-18 | 6.39e-16 | pass |
| cylinder | native | build | 3/2/0 | +3.39e-21 | -4.34e-19 | 3.48e-18 | 2.62e-17 | pass |
| cone | native | build | 3/2/0 | +3.39e-21 | -8.67e-19 | 1.36e-18 | 1.89e-16 | pass |
| bore | native | build | 7/14/8 | -3.39e-21 | +0 | 2.09e-18 | 7.26e-16 | pass |
| chamfer | native | build | 5/4/0 | +0 | -3.47e-18 | 2.74e-18 | 2.86e-16 | pass |
| torus | native | build | 1/0/0 | -5.08e-21 | +1.73e-18 | 6.31e-18 | 6.12e-16 | pass |

The second native comparison includes all nine components of the
inertia tensor about the centre, in world axes at 1 kg/m³. The relative
error is the Frobenius norm of the difference divided by the norm of
the reference tensor, with a limit of 1e-8. This works when a product
of inertia is zero by symmetry. The off-centre bore exercises a nonzero
product. A replay of the nine locally retained exports from the first
table also passed this test after the cone fix.

A repeat native run supplied the [offline measurements](onshape-referee/native-2026-12-14.json).
Each array contains face, edge and vertex counts, volume and area,
centroid XYZ and three rows of inertia, all in SI. CI checks both the
local fixture and its XT round trip against these fixed measurements.
The live command never updates the baseline.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| sphere | x_t | REST | 1/0/0 | +1.69e-21 | +0 | — | — | pass |
| sphere | x_t | return | 1/0/0 | +0 | +0 | 0 | 0 | pass |
| block | x_t | REST | 6/12/8 | -6.78e-21 | +0 | — | — | pass |
| block | x_t | return | 6/12/8 | +0 | +0 | 0 | 0 | pass |
| cylinder | x_t | REST | 3/2/0 | +3.39e-21 | +0 | — | — | pass |
| cylinder | x_t | return | 3/2/0 | +0 | +0 | 0 | 0 | pass |
| cone | x_t | REST | 3/2/0 | +0 | -1.73e-18 | — | — | pass |
| cone | x_t | return | 3/2/0 | +0 | +0 | 1.18e-19 | 1.63e-16 | pass |
| bore | x_t | REST | 7/14/8 | -3.39e-21 | +0 | — | — | pass |
| bore | x_t | return | 7/14/8 | +3.39e-21 | +0 | 2.6e-18 | 2.09e-16 | pass |
| chamfer | x_t | REST | 5/4/0 | +0 | -3.47e-18 | — | — | pass |
| chamfer | x_t | return | 5/4/0 | +0 | -8.67e-19 | 1.27e-19 | 1.23e-16 | pass |
| torus | x_t | REST | 1/0/0 | +0 | +3.47e-18 | — | — | pass |
| torus | x_t | return | 1/0/0 | +0 | +0 | 0 | 0 | pass |

This last XT run used the compact writer for all seven fixtures. All
seven returned a single checkable body. Counts matched exactly, with
maximum centre error 2.6e-18 m and relative inertia error 2.09e-16.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| rounded | native | build | 26/48/24 | +6.78e-21 | +8.67e-19 | 1.93e-18 | 4.59e-16 | pass |
| rounded | x_t | REST | 26/48/24 | +5.96e-12 | +5.93e-10 | — | — | DIFF |
| rounded | x_t | return | 26/48/24 | +0 | +3.47e-18 | 2.64e-18 | 3.12e-16 | pass |
| rounded | step | REST | 26/48/24 | +5.96e-12 | +5.93e-10 | — | — | DIFF |
| rounded | step | return | 26/48/24 | +3.39e-21 | +8.67e-19 | 9.7e-19 | 4.96e-16 | pass |
| shell | native | build | 2/0/0 | +6.78e-21 | +3.47e-18 | 6.62e-18 | 5.36e-15 | pass |
| shell | x_t | REST | 2/0/0 | +0 | -1.73e-18 | — | — | pass |
| shell | x_t | return | 2/0/0 | +1.69e-20 | -1.73e-18 | 1.35e-18 | 1.4e-15 | pass |
| shell | step | REST | 2/0/0 | +1.02e-20 | -3.47e-18 | — | — | pass |
| shell | step | return | 2/0/0 | +1.69e-20 | -1.73e-18 | 1.35e-18 | 1.4e-15 | pass |
| lens | native | build | 2/1/0 | -1.65e-12 | -1.85e-13 | 4.05e-18 | 1.83e-06 | DIFF |
| lens | x_t | REST | 2/1/0 | +0 | +4.34e-19 | — | — | pass |
| lens | x_t | return | 2/1/0 | +8.47e-22 | +4.34e-19 | 1.9e-19 | 6.1e-16 | pass |
| lens | step | REST | 2/1/0 | +2.54e-21 | +8.67e-19 | — | — | pass |
| lens | step | return | 2/1/0 | +8.47e-22 | +4.34e-19 | 1.9e-19 | 6.1e-16 | pass |

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| sphere | native | build | 1/0/0 | +1.69e-21 | +0 | 7.49e-19 | 4.21e-15 | pass |
| block | native | build | 6/12/8 | -6.78e-21 | +8.67e-19 | 6.58e-18 | 6.39e-16 | pass |
| cylinder | native | build | 3/2/0 | +3.39e-21 | -4.34e-19 | 3.48e-18 | 2.62e-17 | pass |
| cone | native | build | 3/2/0 | +3.39e-21 | -8.67e-19 | 2.2e-18 | 1.26e-16 | pass |
| bore | native | build | 7/14/8 | -3.39e-21 | +0 | 2.02e-18 | 7.26e-16 | pass |
| chamfer | native | build | 5/4/0 | +0 | -3.47e-18 | 2.74e-18 | 2.86e-16 | pass |
| rounded | native | build | 26/48/24 | +3.39e-21 | +8.67e-19 | 1.84e-18 | 4.59e-16 | pass |
| shell | native | build | 2/0/0 | +0 | -1.73e-18 | 5.14e-18 | 4.58e-15 | pass |
| lens | native | build | 2/1/0 | +0 | +4.34e-19 | 3.21e-18 | 3.13e-16 | pass |
| torus | native | build | 1/0/0 | -5.08e-21 | +1.73e-18 | 6.31e-18 | 6.12e-16 | pass |
| rounded | x_t | REST refined (initial ΔV +5.96e-12, ΔA +5.93e-10) | 26/48/24 | +4.82e-15 | +2.24e-13 | — | — | pass |
| rounded | x_t | return | 26/48/24 | +0 | +3.47e-18 | 2.64e-18 | 3.12e-16 | pass |
| rounded | step | REST refined (initial ΔV +5.96e-12, ΔA +5.93e-10) | 26/48/24 | +4.82e-15 | +2.24e-13 | — | — | pass |
| rounded | step | return | 26/48/24 | +3.39e-21 | +8.67e-19 | 9.7e-19 | 4.96e-16 | pass |
| shell | x_t | REST | 2/0/0 | +0 | -1.73e-18 | — | — | pass |
| shell | x_t | return | 2/0/0 | +1.69e-20 | -1.73e-18 | 1.35e-18 | 1.4e-15 | pass |
| shell | step | REST | 2/0/0 | +1.02e-20 | -3.47e-18 | — | — | pass |
| shell | step | return | 2/0/0 | +1.69e-20 | -1.73e-18 | 1.35e-18 | 1.4e-15 | pass |
| lens | x_t | REST | 2/1/0 | +0 | +4.34e-19 | — | — | pass |
| lens | x_t | return | 2/1/0 | +8.47e-22 | +4.34e-19 | 1.9e-19 | 6.1e-16 | pass |
| lens | step | REST | 2/1/0 | +2.54e-21 | +8.67e-19 | — | — | pass |
| lens | step | return | 2/1/0 | +8.47e-22 | +4.34e-19 | 1.9e-19 | 6.1e-16 | pass |

## 2026-12-14 · Resolving three numerical differences

The rounded block is the 40 × 30 × 20 mm block with 3 mm blends on
all twelve edges. The spherical shell has radii 18 and 20 mm. The lens
is the intersection of two 20 mm spheres 24 mm apart along Z.

* For the rounded block, both REST point estimates differed from local
  integration. The local volume and area lie within the API bounds
  [2.3339885371e-5, 2.3341825299e-5] m³ and
  [0.00472622337, 0.00472630854] m². If both values fall within the
  supplied bounds and counts agree, the harness can measure that same
  imported studio again with high volume accuracy and summed face area.
  The original differences stay visible. The second comparison must pass
  the same tolerances.
* Using equal-radius ellipsoids for the native lens gave a volume
  1.65e-12 m³ too low and unequal transverse inertias. With cap height
  h = 8 mm, the exact volume is 2πh²(R − h/3). Disk integrals in the
  offline tests check all inertia entries independently. Switching the
  construction to spheres and requesting high volume accuracy reproduced
  the analytic values. Both exchange routes also agree.

The final table uses fresh native evaluations, fresh measurements of the
three imported cases and a replay of their previously downloaded returns.
The ten-case offline baseline comes from those native evaluations.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| spline | native | build | 3/2/0 | +9.74e-17 | +2.92e-14 | 5.27e-14 | 1.1e-08 | DIFF |
| spline | x_t | REST refined (initial ΔV -4.39e-10, ΔA -1.32e-07) | 3/2/0 | -1.88e-12 | -5.64e-10 | — | — | DIFF |
| spline | x_t | return | — | — | — | — | — | ERROR XT read failed |
| spline | step | REST | 3/2/0 | +9.74e-17 | +2.92e-14 | — | — | pass |
| spline | step | return | 3/2/0 | +9.74e-17 | +2.92e-14 | 5.27e-14 | 1.1e-08 | DIFF |

The spline fixture uses the same 10 mm radius and 50 mm height as the
cylinder. A two-station loft gives a 9 × 2 rational spline wall. Its XT
return preserved that net in V-fastest order. Onshape repeated both
bounds and flags in the optional extension fields of record 125.
After accepting these identical fields, replay of the same return
passed with counts 3/2/0, zero volume and area difference, centre
error 1.09e-18 m and relative inertia error 9.21e-17.

The refined REST point estimates still differ from the analytic values
by about 1.2e-7 and 1.5e-7 relative. The analytic values are inside
the published response intervals [1.56991147e-5, 1.57159330e-5] m³
and [0.0037674197, 0.0037721390] m². The two planar cap areas match
πr². The difference is on the wall. The strict comparison retains
the discrepancy. The native and STEP controls use analytic cylinders.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| tilted | native | build | 2/1/1 | -7.62e-21 | -1.3e-18 | 5.28e-18 | 2.26e-15 | pass |
| tilted | x_t | import | — | — | — | — | — | ERROR expected one body |
| tilted | step | REST | 2/1/1 | +2.54e-21 | +1.52e-18 | — | — | pass |
| tilted | step | return | — | — | — | — | — | ERROR XT read failed |

The pointed cone runs from (−10, 20, 5) mm to (−1, 8, 41) mm with
an 11 mm base radius. All products of inertia are nonzero. Changing
just the sense on its isolated apex fin from + to ? produced one solid
with counts 2/1/1, ΔV −1.69e−21 m³ and ΔA +2.17e−19 m². The direct
XT return now decodes. Its STEP return additionally carries metadata
on the isolated fin, which has no handle in the core.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| tilted | native | build | 2/1/1 | -7.62e-21 | -1.3e-18 | 5.28e-18 | 2.26e-15 | pass |
| tilted | x_t | REST | 2/1/1 | -1.69e-21 | +2.17e-19 | — | — | pass |
| tilted | x_t | return | 2/1/1 | +5.08e-21 | +1.95e-18 | 1.13e-17 | 2.33e-15 | pass |
| tilted | step | REST | 2/1/1 | +2.54e-21 | +1.52e-18 | — | — | pass |
| tilted | step | return | 2/1/1 | +5.93e-21 | +2.6e-18 | 7.76e-18 | 2.42e-15 | pass |

The last table remeasured the two translated solids and fetched fresh
version 12 returns after the reader fixes. The STEP route preserved an
attribute on the auxiliary apex fin. Numbered attribute lists and the
isolated fin now pass validation. Offline tests exercise both kinds of
fin owner and reject a duplicated list ID.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| spline | native | build | 3/2/0 | -6.78e-21 | -2.6e-18 | 7.81e-19 | 1.06e-13 | pass |
| spline | x_t | REST refined (initial ΔV -4.39e-10, ΔA -1.32e-07) | 3/2/0 | -1.88e-12 | -5.64e-10 | — | — | DIFF |
| spline | x_t | return | 3/2/0 | -3.39e-21 | -8.67e-19 | 3.74e-18 | 1.27e-16 | pass |
| spline | step | REST | 3/2/0 | -6.78e-21 | -2.6e-18 | — | — | pass |
| spline | step | return | 3/2/0 | -1.36e-20 | -3.04e-18 | 3.02e-18 | 1.06e-13 | pass |

### Spline diagnostics

The last table uses a fresh independent cylinder and new measurements
and exports of both imported solids. The local rational wall previously
used one eight-point Gauss panel per knot span. Halving spans in the
directions with variable weights reduced the native tensor error from
1.1e−8 to 1.06e−13. All twelve native observations are checked offline.

One REST estimate still exceeds the strict tolerance. As an independent
check, a 33 × 9 grid of Onshape tangent planes on the one nonplanar
face included both ends of each normalized parameter range. Of the 297
origins, the maximum radial error from 10 mm was 3.47e−18 m. The maximum
distance between a unit normal and the outward radial direction was
2.49e−16. Heights ranged from 0 to 0.05000000000000001 m. The sampled
geometry and both exported solids agree with the analytic control.
Sampling does not replace the failed numerical check. A complete live
run returns nonzero while this difference persists.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| cone | x_t | REST | 3/2/0 | +0 | -8.67e-19 | — | — | pass |
| cone | x_t | return | 3/2/0 | +0 | +0 | 1.35e-19 | 2e-16 | pass |
| cone | step | REST | 3/2/0 | +3.39e-21 | -8.67e-19 | — | — | pass |
| cone | step | return | 3/2/0 | +0 | +8.67e-19 | 2.66e-18 | 2.24e-16 | pass |
| chamfer | x_t | REST | 5/4/0 | +2.03e-20 | +0 | — | — | pass |
| chamfer | x_t | return | 5/4/0 | +0 | -8.67e-19 | 1.74e-18 | 1.23e-16 | pass |
| chamfer | step | REST | 5/4/0 | +1.36e-20 | -1.73e-18 | — | — | pass |
| chamfer | step | return | 5/4/0 | -1.36e-20 | -8.67e-19 | 4.09e-18 | 3.18e-16 | pass |
| tilted | x_t | REST | 2/1/1 | -8.47e-22 | +2.17e-19 | — | — | pass |
| tilted | x_t | return | 2/1/1 | +5.93e-21 | +1.95e-18 | 1.13e-17 | 2.59e-15 | pass |
| tilted | step | REST | 2/1/1 | +3.39e-21 | +1.52e-18 | — | — | pass |
| tilted | step | return | 2/1/1 | +5.93e-21 | +2.6e-18 | 7.76e-18 | 2.47e-15 | pass |

Here all six imports and all six exports were fresh after 81d9b2f
aligned the core cone axis with the Onshape convention. Cones written
before the XT boundary fix (46b9470) need regeneration. The intermediate
writer with the boundary conversion already produced the verified
orientation. This comparison covers complete circular rims and the
isolated apex. It does not establish the parametrization of partial rims.

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| spline | x_t | REST refined (initial ΔV -4.39e-10, ΔA -1.32e-07) | 3/2/0 | -1.88e-12 | -5.64e-10 | — | — | DIFF |
| spline | x_t | return | 3/2/0 | -3.39e-21 | -8.67e-19 | 3.74e-18 | 1.27e-16 | pass |
| spline | x_t | 1 wall, 297 samples, max errors radius 3.47e-18 m, normal 2.48e-16, ends 6.94e-18 m | — | — | — | — | — | pass |

## 2026-12-14 · Live Onshape comparisons

F/E/V are observed counts. Differences are observed minus local.
A dash marks unavailable mass properties.

| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |
|---|---|---|---|---:|---:|---:|---:|---|
| sector | native | build | 5/9/6 | +8.47e-22 | -4.34e-19 | 6.25e-18 | 6.71e-16 | pass |
| sector | x_t | REST | 5/9/6 | +1.69e-21 | +0 | — | — | pass |
| sector | x_t | return | — | — | — | — | — | ERROR rate limited, retry later |
| sector | step | import | — | — | — | — | — | ERROR rate limited, retry later |

The sector turns a trapezoid with radii 20 and 10 mm through 120°
about the Z axis over 30 mm height. It tests two partial rims and
the two planar ends. Onshape built it from four sketch segments and a
partial revolve. Local XT and STEP readbacks match the native result.
The rate limit prevented the last three measurements. The local OCCT
STEP readback now covers this sector.

## 2026-12-14 · Backoff and operation controls

The retry of the existing sector XT export received HTTP 429 with a
minimum delay of 83,120 seconds. Resume no earlier than 2026-12-16
03:14 UTC. Reuse the translated sector for the missing XT return.

The following cases passed local model, XT and STEP checks. They have
no Onshape observations yet. Their independent controls check topology,
volume, surface area, centre and all nine entries of the inertia tensor.
For these three cases and the sector, the independent calculation
integrates horizontal slices in polar coordinates, then shifts the
moments to the centre. The sector exercises all three products of
inertia. Each check covers the model and both decoded files.

| Case | Construction (mm) | F/E/V | Independent control |
|---|---|---|---|
| union | Two R20 spheres, centres 24 apart | 2/1/0 | Subtract both common spherical caps |
| rims | R20 cylinder, height 30, both rims rounded R2 | 5/4/0 | Integrate the radius of each quarter circle about the axis |
| offset | R20 to R10 frustum, height 30, all faces out 2 | 3/2/0 | Shift the generator along its normal and intersect both displaced caps |

### Resuming the small batches

The ignored `.referee/` directory survives Cargo cleanups. Keep it
between runs. It holds the original `sector-x_t.studio` checkpoint,
the Retry-After deadline, translation jobs, cached reports and raw
returns by SHA-256 digest. Exports are decoded locally on every replay,
even during cooldown. A failed read can be retried after a reader fix.
A new input gets a separate checkpoint. The first failure stops the
batch. Wait ten seconds between uncached cases.

`xt-history.json` records hashes reconstructed from 8ba82c2 for the
13 previously exercised XT inputs. All matched the current writer when
the cache was introduced. For the 12 completed inputs, the historical
report substitutes for raw returns lost in a build directory cleanup.
An unchanged historical fixture skips the API entirely. Only the sector
still needs its first successful return. Its existing studio is valid
only for the recorded digest. No Onshape STEP or general construction
calls are scheduled.

## 2026-12-15 · D-bar chamfers

The offline `dbarcut` case cuts both straight edges of the D-bar with
2 mm setbacks. The distance across the cylinder is the chord. On a
unit-radius, height-3 bar with the flat at x = 0.5, the local 7.9.3.1
binary gave volumes 7.555024771515189 and 7.468809220513172 at 0.1
and 0.2. Arc lengths gave 7.555036805099609 and 7.469019766140975.

The 10 mm radius fixture with cadquery-ocp 8.0.1.1 gave F6 E12 V8
on all three routes, with volume differences below 3e-20 cubic metres.
The offline suite passed 84/84 each in AP214 and AP242.

### AP242 with an attached mesh

The offline suite now includes the `ap242-mesh` output of the block,
cylinder and chamfered D-bar. With a shape representation relationship,
OCCT imported the display triangles alongside the exact solid and
measured twice the volume of the block. A representation relationship
named `tessellation` preserves one exact solid in all three readbacks.
AP242 passed 87/87, AP214 84/84. This checks the exact shape in a file
containing both representations. The Rust Part 21 test checks the
coordinate and triangle records separately.

## 2026-12-15 · Semantic AP242 form tolerances

`referee cylinder ap242-pmi` emits the cylinder with three face tolerances
after the usual measurement line. In an independent local readback using
cadquery-ocp 7.9.3.1, STEPCAF with GDT mode enabled reported two flatness
values of 0.02 mm and one cylindricity value of 0.04 mm. This was a manual
black-box check. The Rust tests cover face targeting, unit conversion,
invalid associations and read/write stability.

The offline AP242 suite now checks the same cylinder through STEPCAF
in cadquery-ocp 8.0.1.1. Follow the three labels to distinct faces and
check the type and magnitude against each target surface. The usual
shape measurements run on the same file. Run
`python onshape-referee/occt.py --schema ap242 --case cylinder` after
building the referee example. As negative controls, changing the wall
value to 0.08 mm or sending both flatness records to the same cap each
failed the check.

## 2026-12-15 · Chamfering a rim of lines and arcs

The offline `rrbevel` case uses the same 40 × 30 × 10 mm plate as
`rrplate`, with four 5 mm corner radii and a 2 mm chamfer around the
top. Its triangular section has area 2 mm² and its centroid follows
100 mm of straight edges plus a full turn at radius (5 − 2/3) mm.
The remaining volume is 11,530.943891 mm³. Both AP214 and AP242 gave
18 faces, 40 edges and 24 vertices in the independent build and both
STEP directions. The complete offline suites passed 87/87 and 91/91
respectively, including the AP242 cylinder tolerance check.

### AP242 roundness and surface profile

The cylinder's `ap242-profile` route checks 0.01 mm roundness on the
wall and 0.03 mm surface profile on each distinct cap. The offline
STEPCAF reader checks the three targets, tolerance kinds and magnitudes.

### D-bar rim extensions

`dbarbevel` and `dbarrim` treat the two curved ends of the same D-bar
with a 2 mm setback and a 2 mm radius respectively. Both have six faces,
twelve edges and eight vertices. The independent local builds measured
7,422.698194 mm³ and 7,512.623194 mm³ respectively. Both matched the
kernel and both OCCT files imported successfully in AP214 and AP242.

The chamfer also passed in the other direction. Its plane-cone
intersection is an exact rational quadratic. The fillet's offset
plane-torus intersection is a quartic and still lacks a writer in
OpenKernel, so that case covers the native build and OCCT export only.
The offline suite passed 92/92 AP214 and 97/97 AP242.

### AP242 primary datum and exact D-bar construction

The AP242 block now carries 0.02 mm parallelism on its top and 0.03 mm
perpendicularity on one side. STEPCAF resolves each reference to datum A
on the bottom face. The check follows both target labels and datum labels
to their face centres.

For `dbarrim`, the local CSG row compares two orders of construction.
OpenKernel exports the whole rounded rod intersected with a half-space,
reads that expression back and evaluates it. The comparison shape was
rounded after clipping. The local OCCT 8 reader did not produce a solid
from the CSG file in either protocol. The native and return rows compare
the reconstructed shape against the independent OCCT build and its B-rep
export. The local CSG row measures OpenKernel alone.

### 2026-12-15 · Analytic blends and rolled shell openings

The offline suite adds three STEP transfers per schema. These cases
check OCCT's reading of the exported solid. They have no separate
native construction or return transfer. AP214 and AP242 both gave
the following results, with the usual comparison thresholds.

| Fixture | OCCT F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error |
| --- | --- | --- | --- | --- | --- |
| Linear radius | 7/15/10 | +5.2e-18 | -5.12e-14 | 8e-14 | 1.24e-11 |
| Two-radius corner | 10/22/14 | -3.39e-21 | -1.73e-18 | 3.94e-18 | 7.25e-16 |
| Rolled tray | 54/116/48 | -4.24e-22 | -5.2e-18 | 4.41e-17 | 3.18e-15 |

With oblique spherical trim curves the tray transferred as a valid
solid but the relative volume difference was 1.78e-8. Changing the
integration method did not fix it. On the imported solid each 4 mm
octant had 2.97e-6 mm² excess area. Aligning the sphere frame with
the three great-circle quadrants gives constant-parameter trims.
OCCT creates one degenerate pole edge per octant. The suite verifies
all 16 on the tray and all eight on the rounded block explicitly.

## Nearly parallel blocks · native Onshape run · 2026-12-15

All 18 intersections and five unions returned a single solid. These were
the 23 saved disagreements from the classic stress sweep. Each row
reports **volume in mm³ / area in mm²**. The [CSV](onshape-referee/near-parallel-2026-12-15.csv)
has the input parameters, unrounded measurements, centroids, Onshape
face counts and a zero-angle control. OpenKernel and clipping agree in
every displayed digit.

| Seed / index | Operation | Parasolid via Onshape | OpenKernel | OCCT | Independent clipping |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 / 82 | Intersection | 78019.636087 / 13880.449780 | 78019.459812 / 13880.421989 | 78019.461359 / 13880.424618 | 78019.459812 / 13880.421989 |
| 1 / 106 | Intersection | 52257.449809 / 11751.133034 | 52257.421630 / 11751.126700 | 52257.410984 / 11751.124627 | 52257.421630 / 11751.126700 |
| 1 / 130 | Intersection | 51059.088589 / 9603.218221 | 51059.016706 / 9603.205446 | 51059.017810 / 9603.206887 | 51059.016706 / 9603.205446 |
| 42 / 2 | Intersection | 56818.755789 / 11533.065423 | 56818.702838 / 11533.055000 | 56818.706362 / 11533.058276 | 56818.702838 / 11533.055000 |
| 42 / 34 | Intersection | 37679.114167 / 8092.724532 | 37679.091438 / 8092.719902 | 37679.086519 / 8092.713059 | 37679.091438 / 8092.719902 |
| 42 / 42 | Intersection | 33603.760878 / 10927.783528 | 33603.719270 / 10927.770525 | 33603.720277 / 10927.771836 | 33603.719270 / 10927.770525 |
| 42 / 50 | Intersection | 29169.438965 / 8027.195544 | 29169.410962 / 8027.188157 | 29169.412365 / 8027.190063 | 29169.410962 / 8027.188157 |
| 42 / 66 | Intersection | 25310.211088 / 7598.081883 | 25310.183689 / 7598.073684 | 25310.184858 / 7598.073447 | 25310.183689 / 7598.073684 |
| 42 / 106 | Intersection | 23259.151342 / 5338.287101 | 23259.136132 / 5338.283612 | 23259.139122 / 5338.284560 | 23259.136132 / 5338.283612 |
| 42 / 130 | Intersection | 54103.131107 / 10063.618044 | 54103.086242 / 10063.610215 | 54103.084150 / 10063.607375 | 54103.086242 / 10063.610215 |
| 42 / 154 | Intersection | 115356.708258 / 19429.149020 | 115356.575549 / 19429.126863 | 115356.577404 / 19429.127646 | 115356.575549 / 19429.126863 |
| 777 / 18 | Intersection | 28952.969006 / 8466.215840 | 28952.935786 / 8466.206329 | 28952.934480 / 8466.205050 | 28952.935786 / 8466.206329 |
| 777 / 90 | Intersection | 85495.258788 / 14184.627645 | 85495.212695 / 14184.620170 | 85495.224634 / 14184.628674 | 85495.212695 / 14184.620170 |
| 777 / 154 | Intersection | 38457.084353 / 8862.385887 | 38457.046519 / 8862.377527 | 38457.047988 / 8862.376123 | 38457.046519 / 8862.377527 |
| 2026 / 34 | Intersection | 63907.370445 / 14721.620082 | 63907.314364 / 14721.607166 | 63907.309695 / 14721.606381 | 63907.314364 / 14721.607166 |
| 2026 / 35 | Union | 56360.575133 / 11664.314086 | 56360.587767 / 11664.317727 | 56360.580064 / 11664.321654 | 56360.587767 / 11664.317727 |
| 2026 / 43 | Union | 95209.156388 / 13840.509521 | 95209.191041 / 13840.516181 | 95209.181708 / 13840.513027 | 95209.191041 / 13840.516181 |
| 2026 / 155 | Union | 165236.751667 / 24054.796750 | 165236.791977 / 24054.805028 | 165236.765686 / 24054.799816 | 165236.791977 / 24054.805028 |
| 9001 / 10 | Intersection | 41723.848741 / 11413.072515 | 41723.799245 / 11413.059283 | 41723.800381 / 11413.060312 | 41723.799245 / 11413.059283 |
| 9001 / 35 | Union | 156444.607090 / 19873.458149 | 156444.641184 / 19873.464147 | 156444.652192 / 19873.463029 | 156444.641184 / 19873.464147 |
| 9001 / 58 | Intersection | 93137.932655 / 14760.228293 | 93137.782175 / 14760.204446 | 93137.780492 / 14760.204219 | 93137.782175 / 14760.204446 |
| 9001 / 82 | Intersection | 95022.518332 / 14798.527397 | 95022.433786 / 14798.514840 | 95022.441691 / 14798.522509 | 95022.433786 / 14798.514840 |
| 9001 / 131 | Union | 65136.091857 / 14369.405255 | 65136.114043 / 14369.412101 | 65136.105732 / 14369.408970 | 65136.114043 / 14369.412101 |

### Interpretation

At the specified rotations (about 2.0–6.5 microradians in magnitude),
OpenKernel was closest to the independent polygon calculation on all
23 volumes and all 23 areas. Maximum relative differences from clipping
were as follows.

| Measurement | OpenKernel | OCCT | Parasolid via Onshape |
| --- | ---: | ---: | ---: |
| Volume | 6.67e-16 | 2.04e-7 | 2.26e-6 |
| Area | 6.67e-16 | 8.46e-7 | 2.01e-6 |

Onshape returned larger volumes and areas for every intersection and
smaller ones for every union compared with clipping. Seed 1, index 82
had the largest relative difference on both measures. All Onshape
volumes and areas were within 7.21e-12 relative of the **zero-angle**
calculation. At zero angle the second footprint lies inside the first
and shares two boundary lines. The intersection is a rectangular prism
0.75w × 0.8d × 0.8h. The union follows by adding the two blocks and
subtracting the intersection for both volume and area. This control
was computed locally. The observations cannot distinguish how the
transform, Boolean or measurement stages handled those tiny angles.

### Method and calls

Replayed the 23 inputs locally with OpenKernel, binary OCCT 8.0.1.1.0
and polygon clipping in `part_fuzz.py`. Checked the results against the
saved stress records before sending dimensions. The [batch function](onshape-referee/near-parallel.fs)
used native cuboids and rotated the second block around the vertical
line through its footprint center. Each operation started with two solids.
The batch measured high-accuracy volume, face area and approximate
centroid, then removed the transient solid before the next pair.

One account, **three successful API requests**. Created one public
synthetic document, located its empty Part Studio and evaluated all
23 cases in one request. No translation, export, usage probe, retry or
rate-limit response. The local checkpoint is separate from any XT
fixture. Replaying the cached measurements used zero API requests.

## Native family round · 2026-12-15

[Per-family rates, controls and offline replay](PARITY.md).
Amy authorized up to 300 attempts for this round. Used 33 FeatureScript
requests on the original account and studio, all HTTP 200.
The existing positive evaluation reading of 100 applied to that
endpoint window. For this approved round only, the locked runner
allowed evaluations while that reading exceeded five, kept the
annual reserve of 300, and counted retries against the round cap.
The final evaluation header was 67. The creation hold remains unchanged.
No new documents or accounts. The 23 disputed measurements came from
the previous cache. Those three calls remain in the annual count.
