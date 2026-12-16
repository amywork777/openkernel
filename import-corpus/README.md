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

## Current 512-file milestone

Source `2ced011` adds independent exterior/cavity-shell orientation repair and
fixes OCCT overload selection that discarded cavity shells during independent
STEP transfer. Original box-with-cavity controls verify topology, volume, area
and centroid; native controls cover all four shell-orientation combinations.
All 938 release workspace tests, both strict Clippy configurations, fmt and 15
harness/referee controls pass. The 512-file replay is running; the historical
256-file results below are not pass rates for the enlarged corpus. Reference
changes are distinct from native repair gains. IGES import remains unsupported.

## Recorded 256-file replay

| Source | Files | Strict valid | Valid after native healing | OCCT mass matches after native healing |
| --- | ---: | ---: | ---: | ---: |
| ABC | 1 | 0 | 1 | 1 |
| Fusion 360 Gallery | 224 | 222 | 223 | 213 |
| NIST MBE PMI | 28 | 22 | 22 | 22 |
| u-blox | 3 | 3 | 3 | 3 |
| **Total** | 256 | 247 | 249 | 239 |

Source `b8695da` passes fmt, strict default/all-feature Clippy, all 918 release
workspace tests and 14 harness/referee controls. The frozen binary and manifest hashes
are recorded in `validation.json`.

The original 124-file subset now has 115 mass matches, up from 108. **7 of the original
16 unresolved comparisons are resolved**; 9 remain. All 20/20 pilot files match.
Previously matching cases that regressed: 0.

The default-budget validity rate is 97.3% (249/256), and the mass-match rate is 93.4%
(239/256). Results include seven import/topology failures and ten valid-import
unresolved comparisons. Unsupported inputs, invalid references and timeouts remain in
the denominator. `results.json` retains every error, measurement and topology delta.

Raw OCCT transfer measurements yield 235 mass matches; prepared references yield 239.
Reference preparation is recorded separately and is not native healing. Importing OCCT's
rewritten output matches 91/256; this diagnostic does not increase native counts.

Successful native-healing runs rebuild 95,508 pcurves and split 2 disconnected vertex
fans. Curved sewing and spline reconstruction have original synthetic regression
coverage. The default 0.1 µm budget does not permit repairing the 5–50 µm NIST trim
deviations.

`diagnostics.json` records explicit 10/100 µm budget trials separately. At 100 µm, FTC11
reconstructs three faulty spline trims; CTC05 and STC07 also become valid through pcurve
repair. All three match the unchanged mass thresholds. CTC04 and STC10 remain invalid
even at 100 µm. These larger-budget outcomes do not count toward the headline rates.
Tessellated-only input is not claimed as recovered exact B-rep.

The remaining failures comprise five NIST edge/support problems, one tessellated-only
file, one newly found toroidal loop-orientation failure, one unsupported mass boundary
and nine mass mismatches. The comparisons include area integration uncertainty.
Tightening OCCT's requested integration precision changes two spline-model areas
materially; those cases remain unresolved. No per-file repair branches or relaxed
comparison thresholds are used.

## Stages and acceptance

- **native**: strict import, validation and mass properties in metres.
  Assemblies use placed occurrences.
- **native_healing**: `read_for_healing(text, 1e-7)` followed by `heal_body`.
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
| Orientation | Resolve erroneous face senses and reverse inward closed bodies; separate disconnected vertex fans in a transaction |
| Splines | Exact parameter normalization; reconstruct faulty trims from analytic support intersections when the old spline fits an explicit repair tube |
| Pcurves | Project missing fin curves onto their support, accept paired tolerant-edge representations only after validation, retain usable closed-edge intervals |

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
