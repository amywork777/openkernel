# Public STEP import and native healing corpus

The manifest pins **512 distinct public files**: 28 NIST MBE PMI models,
224 Fusion 360 Gallery files, the official ABC STEP sample, three u-blox
manufacturer models, and 256 KiCad component models across 87 library categories. It preserves the original 20-file pilot, adds all
remaining NIST archive STEP members, and takes the first STEP member of the
first 222 sorted Fusion design IDs. Selection does not depend on outcomes.
KiCad selection cycles through sorted categories and paths, excluding files over
25 MiB and duplicate content, before observing import outcomes.
This is an interoperability corpus, not an industry-wide pass-rate estimate.

Geometry and archives stay in the gitignored `.referee/import-corpus/` cache.
Only source code, manifests, hashes and measurements are committed. The
manifest's `terms` and the repository-root `SOURCES.md` retain attribution and
usage terms. Fusion data is for non-commercial research; ABC creator rights
are not blanket redistribution permission. Public manufacturer parts replace
GrabCAD uploads with unclear permissions. No proprietary kernel binaries or
documentation are used; OCCT is an external local referee.

## Reproduce

```sh
python3 import-corpus/fetch.py
python3 import-corpus/cargo_locked.py build --release -p openkernel-step --example import_corpus
python3 import-corpus/run.py --occt-python /path/to/ocp-venv/bin/python
/path/to/ocp-venv/bin/python -m unittest discover -s import-corpus -v
```

The recorded referee environment uses Python 3.12 and OCP 8.0.1.1. Downloads
and archive members have SHA-256 checks, bounded sizes and a 10 GiB disk floor.
Cargo uses `/tmp/openkernel-cargo-amy.lock`, `CARGO_BUILD_JOBS=4` and no
incremental compilation. The runner isolates each file/stage in a subprocess,
keeps timeouts and failures in the denominator, and saves after every file.
`--reuse-occt` accepts only matching source, referee script, interpreter path
and rewritten-output hashes; the cached referee's version remains recorded.
The native executable also supports `--export PATH` and `--face-mass` for
reproducible geometry and per-face diagnostics. `--heal --budget 1e-4` explicitly
permits up to 100 µm of repair. The reader's 0.1 µm minimum uncertainty remains
fixed, so increasing the repair budget alone does not hide input faults.
Larger-budget diagnostics are separate from default-budget pass rates.

## Recorded 512-file replay

| Source | Files | Strict valid | Valid after native healing | OCCT mass matches, strict or healed |
| --- | ---: | ---: | ---: | ---: |
| ABC | 1 | 0 | 1 | 1 |
| Fusion 360 Gallery | 224 | 223 | 224 | 219 |
| KiCad | 256 | 225 | 250 | 247 |
| NIST MBE PMI | 28 | 22 | 22 | 22 |
| u-blox | 3 | 3 | 3 | 3 |
| **Total** | 512 | 473 | 500 | 492 |

Source `f3f7ba3` integrates the published kernel and sheet source milestones and passes fmt, strict default/all-feature Clippy, 1069 release workspace tests and 22 harness/referee controls. `validation.json` records clean source, frozen executable, manifest and log hashes.

Default-budget validity is 97.7% and strict-or-healed mass matching is 96.1%. Healing alone matches 492/512. **Strict matches lost after healing: 0. Previously matching cases lost: 0.** All 20 pilot cases match.

The previous 256-file subset retains 245 matches. Of the nine outstanding original default-budget failures, 2 have resolved and 7 remain. The original 124-file subset has 117 matches versus its first 108. Unsupported inputs, invalid references and timeouts stay in the denominator.

NURBS inversion now searches competing knot patches when the nearest sample converges to a wrong return branch. Exact rational control hulls and directional distance bounds prune the search; cached samples supply starts on the correct side of interior knots. Original nearby-branch, rational/scaled/oblique, cached-transform, analytic wall-mass, and nonuniform tensor-hull regressions pass. Geometry and parameter values are unchanged. Local searches still do not certify every minimum inside a knot patch.

On one unresolved Fusion model this reduces volume disagreement from 5.154e-10 to about 1.334e-12 m³ and centre disagreement from 59.43 to 0.116 µm. It remains outside the fixed limits and is not counted as a new pass. A controlled sheet-family run is 21.49 seconds versus 13.62 seconds for the original single-seed method; the combined sheet-source run is 19.85 seconds. The rejected midpoint prototype took 159 seconds. The organic-blend family takes 28.21 seconds versus 11.14 seconds in the prior gate (different integrated sources, not a controlled speed claim). Pass criteria and the 60-second per-file budget are unchanged.

Independent closed-surface flux diagnostics on another unresolved Fusion model agree with native per-face integration but expose a nonzero total oriented normal integral. Its volume is sensitive to integration origin within the tolerance-closed boundary (the source declares 10 µm connection uncertainty). This is recorded as a limitation, with no reference or comparison adjustment.

Closed spline carriers now recover a missing periodic chart only at a geometrically closed, direction-continuous seam within both the explicit repair budget and model resolution. Recovery is restricted to carriers taking a backwards finite interval on a face with an orientation fault, and accepted only when the transaction reduces faults without introducing any. Curve identity, control points, knots, weights and metadata remain unchanged. Original scaled/oblique cylinder-strip, already-valid finite chart, over-budget gap, corner and stationary-seam controls pass. That earlier milestone added one valid import and mass match over the preceding 499/491 replay.

The latest native healing separates overused solid edges only when face connectivity at
both endpoints independently gives identical opposing-fin pairs, then separates endpoint
fans in the same validated transaction. Original scaled/posed tetrahedra and open-fan
rejection controls pass. A per-face sliver-measure cache avoids repeated whole-body
validation; accepted merges invalidate both affected faces. An adjacent-sliver chain
verifies recomputation prevents extra merges. The previously timed-out 3,094-face model
completes a targeted import/heal/validate/mass run in 11 seconds versus 61.5 seconds for
the prior healing step alone, under the unchanged 60-second harness budget. Native
healing also separates disconnected sheet-shell components after sewing, preserving
geometry, face identities and region membership. Original scaled/oblique two-component
sheets, connected-face controls, shell attribute propagation, idempotence and solid/wire
rejection controls pass. Earlier native changes translate whole torus UV control hulls
by integer turns into the retained radial chart, with a bound on floating-point phase
loss. Original scaled apple/horn patches and excluded-lobe controls cover the reader
change. Native healing stitches only explicitly disconnected consecutive loop vertices
within one fixed geometric budget, then separates unrelated vertex fans in the same
validated transaction. Connected nearby vertices and edge collapse remain excluded, and
shell-disconnecting repairs are rejected. Original scaled/oblique corner, metadata and
coupled-fan controls pass. Earlier STEP reader changes preserve segmented physical rims
when removing verified explicit seam pairs and lift straight UV lines exactly on finite
spline supports. Original cylinder/torus bands, malformed seam controls and a scaled
bilinear saddle with diagonal/shifted/reversed UV lines cover the changes. The preceding
native healing step recovers a missing periodic chart only when complete rational
boundary-curve coefficient bounds fit the explicit repair budget and model resolution,
and the transaction reduces topology faults. Surface identity, senses, control points,
weights and references stay unchanged. Original scaled cylinder, nonsmooth corner and
interior/open seam-gap controls pass. Earlier native changes read circular revolution
bands on apple and horn tori, select the negative-radial spindle lobe separately for
each face from trim vertices, and preserve the full finite domain of a closed
nonperiodic spline at its single seam vertex. Scaled and reversed-profile analytic band
controls and a cornered closed-spline STEP face cover these changes. Distinct vertices
and interior vertices do not expand to the full spline domain. The full model still
passes normal edge/face validation. Extrusion support preserves open curved and straight
spline profiles. Finite supports enclose the control hulls of all face trims sharing the
source surface, including interior extrema beyond trim vertices. Original scaled and
shared-support controls fail before and pass after. Explicit assembly repair decoding
preserves shared definitions and placements, applies the metric uncertainty floor, and
exposes faults to native healing instead of failing in the strict fallback. Original
metre/millimetre orientation and malformed-assembly controls pass. Earlier shell-
orientation, short-arc and closed-hole fixes remain covered.

The preceding referee change converts valid linear-extrusion supports exactly to spline
surfaces with the same parameterisation, exposing profile knot spans to OCCT
integration. An original rectangular-prism control with uneven profile knots fails
analytic volume/area checks before and passes afterward, with unchanged topology. Raw
OCCT properties remain recorded. Earlier reference changes are separate: explicit OCCT
overload selection retains cavity shells; bounded knot-panel quadrature refines
recognized rectangular spline faces of solids only when mixed quadrature orders converge
on every adaptively subdivided knot panel. Split rectangle sides require complete,
nonoverlapping coverage. Stationary-line and split-side controls fail before the new
refinements and pass afterward. Analytic cylinder and box controls, a valid hole
rejection control, polynomial quadrature controls and work-limit checks pass. This
numerical convergence estimate is not a certified global error bound. Raw OCCT
properties and its original error estimates remain recorded alongside per-face
refinement estimates.

There are 3 invalid prepared OCCT references; these cannot pass comparisons even when
numerical measures agree. Raw OCCT properties match 481/512; prepared references match
491/512. No comparison threshold was relaxed. The rewritten-OCCT-file diagnostic matches
250/512 and does not increase native counts.

`diagnostics.json` records the explicit larger-budget NIST trials and unresolved cases.
The 10/100 µm trials do not count toward default 0.1 µm results. Tessellated-only STEP
is not recovered as exact B-rep; native IGES import remains unsupported. Downloaded
models stay in the ignored cache.

## Stages and acceptance

- **native**: strict import, validation and mass properties in metres.
  Assemblies use placed occurrences.
- **native_healing**: `read_for_healing(text, 1e-7)` or, for assemblies,
  `read_graph_for_healing(text, 1e-7)`, followed by `heal_body`.
  The decoder raises understated file uncertainty to the fixed 0.1 µm minimum,
  retains larger existing uncertainties, and exposes topology faults for
  repair. Syntax, bad references and unsupported geometry still fail.
  Every body reports before/after faults and accepted/rejected repair counts.
  Unresolved topology faults never count as successful healing.
- **occt**: independent STEP transfer. For independent parts, transfer all
  B-rep definitions, including auxiliary sheets; for assemblies, transfer
  placed roots. Independent definitions use OCCT's low-level builders plus
  ShapeFix transfer preparation. This preparation is part of the external
  reference, never a native repair. Volume and centroid are integrated per
  solid at 1e-14 and combined by volume; area uses 1e-11. Open sheets contribute
  area, but not enclosed volume. Explicit ShapeFix, sewing and same-domain
  unification follow as separately recorded diagnostic stages.
  Pipeline 3 retains `original` and raw comparisons, then independently
  transfers the source for measurement preparation. Inaccurate analytic circle
  pcurves on spherical/cylindrical supports are reprojected and checked at 65
  samples to 1 nm lift accuracy. Periodic spline integration seams are split;
  ShapeFix follows at a maximum 1 nm tolerance. `reference_candidate` and
  preparation operations are recorded; invalid candidates fall back to the
  raw reference. Independent definitions also honor the file's declared length
  uncertainty in edge/vertex tolerance metadata, converting the uncertainty's
  own unit; geometry is unchanged. Conflicting contexts are not combined.
  This is external reference preparation, never native healing.
  These sampled checks are not a global approximation certificate.
- **occt_healed_native**: native import of OCCT's rewritten file, reported
  separately from native healing. Sewing that demotes solids is rejected.

A mass match requires valid native and OCCT topology, volume and area within
1e-5 relative (absolute floors 1e-15 m³ / 1e-12 m²), and centroid distance at
most 1e-7 m. These thresholds are unchanged from the pilot. Sheet-only models
use area centroids. Topology deltas are reported separately because parameter
seams and artificial ring vertices need not be represented identically.
Missing measurements are unavailable, never zero or a pass.

## Native repair coverage

`HealOptions` gives explicit model-unit budgets; the input body is unchanged.
Each candidate is checked before acceptance. Existing faults can remain and
are returned to the caller; successful validity is never inferred from having
performed an operation.

| Stage | Implemented scope |
| --- | --- |
| Sew gaps | Complete line/circle/compatible NURBS boundary edges within one shell; whole-span control-hull bounds, preserved per-fin traces and tracked original vertex positions |
| Tiny edges | Exact removal of redundant degree-two collinear corners |
| Sliver faces | Merge coplanar partitions selected by area/perimeter width; retain thin walls and noncoplanar bevels |
| Orientation | Resolve erroneous face senses, orient exterior/cavity shells independently, and separate disconnected vertex fans in a transaction |
| Splines | Exact parameter normalization; reconstruct faulty trims from analytic support intersections when the old spline fits an explicit repair tube |
| Pcurves | Project missing fin curves onto their support, accept paired tolerant-edge representations only after validation, retain usable ring and single-vertex closed-edge intervals |

Partial/ring gap sewing, arbitrary feature collapse, noncoplanar sliver
removal, arbitrary singular spline reconstruction and inter-body shell
assembly are not implemented by this healer. Reconstructed trims require
plane/plane, plane/cylinder, plane/sphere or plane/cone supports producing a
line or circle. A subdivided control-hull bound certifies the old spline's
proximity to the support; reverse arc coverage uses sampled checks. Invalid
knot arrays and general surface reconstruction remain unsupported. Pcurve
approximation uses the existing adaptive fitter and
sampled topology checks; it is not a global approximation-error certificate.
Assembly decoding still uses the strict graph reader before native healing.

## Pilot comparison fixes

All five formerly failing comparisons pass the original thresholds:

- ABC: per-solid OCCT integration removes a compound-centroid quadrature error.
- CTC04: include the two auxiliary sheets omitted by ordinary root transfer.
- CTC01/02: differentiate the surface projection of tolerant trim curves;
  use rotation-consistent radial volume moments.
- CTC05: close gaps between projected trim endpoints in the Green integral,
  including spline supports and either integration direction.

The expanded corpus also exposed a spherical surface whose artificial seam
loop was being counted as a physical boundary. Removing balanced opposite
uses of the same cuts from closed-support mass boundaries preserves the
full-surface contribution while subtracting real holes. An original analytic
sphere-with-hole regression tests tiny seam rotations after translation; the
public Fusion case now matches OCCT with a 5.72 nm centroid difference.

Synthetic regressions cover the native fixes, including analytic projected
cylinders, rigid-motion consistency and a spline sheet with a toleranced trim
gap. All three original projected-trim regressions fail on the pre-fix mass
implementation and pass with the corrections. Referee controls cover per-solid
centroids, auxiliary sheets, generic shape representations, units and open-face
mass. Reader regressions distinguish
complex presentation mappings from geometric instances and exercise explicit
repair decoding. General fixes contain no model identifiers or corpus-specific
acceptance exceptions.

`pilot-manifest.json` and `pilot-results.json` preserve the previous milestone
(19/20 strict imports, 20/20 with tolerance import, 15/20 mass matches).
`baseline.json` is the older exploratory baseline. `results.json` and
`validation.json` record the expanded replay and validation, including the
binary/manifest hashes, source revision, failures and separate stage counts.

Paired replay audits
-------------------

Use `audit_replay.py BASELINE CANDIDATE --baseline-root /absolute/old/worktree
--candidate-root /absolute/new/worktree --output audit.json` for paired reports
(512 cases by default). Roots are explicit inputs, not inferred from failures.
Only the exact worktree root at path boundaries is replaced in string values;
the existing exclusion of measured `seconds` is unchanged. Relative filenames,
traceback line numbers, exception types/messages, statuses, geometry, case IDs,
summaries and the existing fixed provenance fields still compare strictly.
Raw reports are never rewritten; their SHA-256 hashes and the explicit roots
are recorded in the audit receipt.

The polar support-window replay exposed identical OCCT tracebacks emitted from
different worktrees. Its original raw-text audit failure is retained as excluded
harness evidence. This general comparison fix does not turn that OCCT exception
into a successful import or change any geometry tolerance. Regression tests in
`test_audit_replay.py` check root-only equivalence and reject changed errors,
relative paths, line numbers, geometry, statuses, external paths and root-prefix
collisions.
