# Public STEP import and native healing corpus

The manifest pins **124 distinct public files**: 28 NIST MBE PMI models,
92 Fusion 360 Gallery files, the official ABC STEP sample, and three u-blox
manufacturer models. It preserves the original 20-file pilot, adds all
remaining NIST archive STEP members, and takes the first STEP member of the
first 90 sorted Fusion design IDs. Selection does not depend on outcomes.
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
reproducible geometry and per-face diagnostics.

## Recorded expanded replay

| Source | Files | Strict valid imports | Valid after native healing | OCCT mass matches after native healing |
| --- | ---: | ---: | ---: | ---: |
| NIST MBE PMI | 28 | 21 | 21 | 21 |
| Fusion 360 Gallery | 92 | 89 | 89 | 83 |
| ABC sample | 1 | 0 | 1 | 1 |
| u-blox manufacturer parts | 3 | 3 | 3 | 3 |
| **Total** | **124** | **113 (91.1%)** | **114 (91.9%)** | **108 (87.1%)** |

Strict import alone matches 107/124. Importing OCCT's rewritten outputs
matches 41/124; these are a separate diagnostic and do not increase the native
counts. All 20 original pilot files match after native healing, including all
five previously failing comparisons. The denominator includes unsupported
and invalid inputs, timeouts and missing reference measurements.

The ten unresolved imports comprise five NIST models with edge/support
deviations beyond the explicit repair budget, one tessellated-only NIST file,
one unsupported NIST mapping, and three Fusion models with nonmanifold vertex
fans or unresolved loop orientation. Six additional Fusion files import and
validate but fail the fixed mass comparison thresholds. Per-file errors,
mass differences and topology deltas remain in `results.json`.

Successful native-healing runs rebuild 70,070 missing fin pcurves and reject
2,186 candidate repairs. The other native repair stages are exercised by
synthetic regressions; these public originals did not trigger accepted edits
in those stages. Rebuilding pcurves validates batches and recursively isolates
rejected candidates, avoiding a full-body clone and check for every edge.

## Stages and acceptance

- **native**: strict import, validation and mass properties in metres.
  Assemblies use placed occurrences.
- **native_healing**: `read_for_healing(text, 1e-7)` followed by `heal_body`.
  The decoder raises understated file uncertainty to the explicit budget,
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
| Sew gaps | Matching parallel straight boundary edges within one shell; original vertex positions are tracked to prevent chained movement beyond budget |
| Tiny edges | Exact removal of redundant degree-two collinear corners |
| Sliver faces | Merge coplanar partitions selected by area/perimeter width; retain thin walls and noncoplanar bevels |
| Orientation | Resolve erroneous face senses and reverse inward closed bodies |
| Splines | Exact normalization of ill-scaled, nonperiodic NURBS curve parameters; no control-point fitting |
| Pcurves | Project missing fin curves onto their support, accept paired tolerant-edge representations only after validation, retain usable closed-edge intervals |

Curved-gap sewing, arbitrary feature collapse, noncoplanar sliver removal,
singular/invalid spline reconstruction and inter-body shell assembly are not
implemented here. Pcurve approximation uses the existing adaptive fitter and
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
