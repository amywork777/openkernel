# Public STEP import corpus

This is a small, deterministic interoperability corpus, not a representative
industry pass-rate estimate. It contains 20 manifest entries: all eleven NIST
PMI AP203 geometry-only files, the official ABC STEP example, the first five
lexicographically sorted STEP members of Fusion Gallery s2.0.1 extended STEP,
and three u-blox module models. Selection is fixed before measuring outcomes.
The manufacturer models provide explicitly permitted public engineering parts
in place of GrabCAD uploads whose permissions vary by uploader.

Geometry and archives live in `.referee/import-corpus/` (already gitignored).
Only code, provenance, hashes and measurements are committed. See manifest
`terms` and `SOURCES.md` for attribution. Fusion data is for non-commercial
research only; the repository code license does not relicense any dataset.
ABC creator rights are not treated as a blanket redistribution permission.
No proprietary kernel binaries or documentation are used.

## Reproduce

From the repository root, with Rust and a Python environment containing OCP:

```sh
python3 import-corpus/fetch.py
python3 import-corpus/cargo_locked.py build --release -p openkernel-step --example import_corpus
python3 import-corpus/run.py --occt-python /path/to/ocp-venv/bin/python
python3 -m unittest discover -s import-corpus -v
```

The fetcher verifies SHA-256 for files and archives, extracts only named STEP
members, limits downloads to 600 MiB and members to 25 MiB, and enforces the
10 GiB free-space floor. Cargo uses the shared `/tmp/openkernel-cargo-amy.lock`
and four jobs. No credentials, CAD vendor services or native model formats
are involved. The runner executes one file per subprocess with a timeout,
checks hashes, preserves failures, and writes progress after each file.

## What the stages mean

- **native**: strict OpenKernel import, topology check, volume, area and centre
  in metres. Nested assemblies use placed occurrences, not just definitions.
- **native_tolerance_repair**: explicit `read_with_tolerance(text, 1e-7)` for
  independent parts. It raises understated file uncertainty to a declared
  budget, preserves larger existing uncertainties, and validates the result.
  It does not move geometry. Assembly tolerance repair is unsupported.
- **occt**: independent OCCT STEP transfer and validity/mass/topology measures,
  with adaptive 1e-9 integration and volume restricted to closed shells,
  followed by ShapeFix, sewing and same-domain unification. STEP transfer
  itself may already repair inputs. Sewing that demotes solids to shells is
  recorded but rejected. ShapeFix may repair orientation, tolerances, small
  edges and pcurves; no individual repair is claimed solely from success.
- **occt_healed_native**: OpenKernel imports the OCCT-repaired STEP. This is
  explicitly **not** native healing success. Comparisons use original OCCT
  geometry, so a repair changing mass is not rewarded.

Mass agreement requires valid OCCT topology, native topology without faults,
volume and area within 1e-5 relative (absolute floors 1e-15 m³ / 1e-12 m²),
and centroid distance <=1e-7 m. Topology deltas are reported separately:
OpenKernel may remove parameter seams and artificial ring vertices. Success
counts always include the full selected denominator, including missing,
hash-mismatched, unsupported and timed-out files. Failed mass integration
is unavailable, never zero mass or a pass.

General native gap sewing, tiny-edge/sliver merging, orientation repair, spline
reparameterization and missing-pcurve reconstruction remain unimplemented by
this harness. OCCT stages are an external diagnostic for that future work.
No body-specific exceptions or acceptance threshold changes are allowed.

## Current milestone

Reader fixes accept derived conversion-unit dimensions, select actual B-rep
contexts instead of auxiliary presentation contexts, retain junction vertices
on closed edges, follow associated assembly geometry, and resolve placement
frames in either direction. Every change has a synthetic regression. The
strict reader still rejects the ABC example's declared 1e-17 m uncertainty;
its redundant circular vertex is about 3.3e-11 m off its circle. Explicit
1e-7 m tolerance import recovers it without moving the curve.

`baseline.json` preserves exploratory results from cd13ca0, with the final
centroid scorer applied afterward. It used ordinary OCCT integration and
was collected while the assembly probe was being developed; it is not a
fully pinned release benchmark. All three assemblies failed that baseline.
`results.json` records the final binary and manifest hashes, working tree
state, individual errors and separate stage counts. Native definition
selection can include auxiliary sheets that OCCT does not transfer as roots
(NIST CTC04); such differences remain visible rather than being filtered out.

The NIST CTC01/02/04/05 discrepancies remain failures at the fixed
thresholds. Adaptive OCCT integration substantially reduces the CTC02/05
volume differences; excluding open sheets removes the spurious CTC04 volume
difference, while its area/shape-selection difference remains. CTC01 still
has a roughly 0.21 micrometre centroid difference. These require further
geometry/integration investigation, not relaxed acceptance thresholds.

The repaired ABC sample also differs from adaptive OCCT centroid integration
by about 0.12 micrometres, just beyond the fixed 0.1 micrometre criterion;
its volume and area agree. It counts as imported, not as a mass-match pass.

Corpus outcome: strict import 19/20 (95%); explicit tolerance
repair makes all 20/20 importable (100%). Fifteen of twenty (75%) meet all
volume, area and centroid criteria. OCCT-assisted rewritten files import and
match in 5/20 cases, separately reported. This is a fixed pilot corpus.

Validation after integrating main's sheet-modeling milestone: formatting,
strict default/all-feature Clippy, 832 all-feature release workspace tests,
and six Python harness/referee controls passed. The integrated 20-file replay
produced identical measurements. All Cargo work used the shared lock and
four jobs; free space remained above 109 GiB. See `validation.json`.

Main also provides bounded planar-polygon `sew_sheets` from the sheet-modeling
session. This harness does not apply it automatically to general imports;
curved/disconnected repair and the other operations listed above remain open.
