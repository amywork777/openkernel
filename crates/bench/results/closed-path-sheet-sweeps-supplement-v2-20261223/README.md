# Closed-path sheet sweeps: prerequisites, version 2

Version 2 corrects the STEP files of the version 1 supplement
(`closed-path-sheet-sweeps-supplement-20261223`, commit `af55bc4b`) and adds a
gate for the smooth rings a candidate makes. The frozen gate and version 1 stay
as committed: files, results and raw archives. No production source has changed,
and the kernel still refuses every closed path. **No candidate is accepted.**

## 1. The bug in version 1

Version 1 transferred the shape to one `STEPControl_Writer` before its loop over
schemas, so the loop changed only the file name. Every OCCT-written file named
`Ap242` declares AP214. The frozen `selftest.py` has the same fault.

`audit_v1.py` read `FILE_SCHEMA` from all 2,064 STEP files in the two pinned
archives. 150 are mislabelled, all written by OCCT: 144 of version 1, trial runs
included, and 6 of the frozen self-test. All 1,764 kernel-written files declare
the schema in their name.

| Committed version 1 records | Records | Named AP242 but AP214 |
| --- | --- | --- |
| non-planar rings, accepted | 16 | 8 |
| non-planar wrong rings, refused | 56 | 28 |
| rounded, rings of exact faces | 16 | 8 |
| rounded, OCCT pipe, arc profile | 8 | 4 |
| rounded, OCCT pipe, S profile (misses) | 8 | 4 |
| **total** | | **52** |

For these groups version 1 is evidence for AP214 only. Its records of kernel
bodies, of shapes in memory and of altered records are not affected. The frozen
self-test reports only its `Ap214` records, so its ten verdicts stand, for AP214.

## 2. The correction

`writer.py` sets `write.step.schema`, checks that OCCT took the value, and only
then constructs and transfers a writer, one for each schema. `headers.py` parses
`FILE_SCHEMA` of the finished file. It is checked when a file is written, when it
is judged, and once more over every STEP file of a run, the kernel's included. A
wrong label stops the gate. Judges, shapes and budgets are version 1's code,
checked against its pins.

| Group | As expected | Of these genuine AP242 |
| --- | --- | --- |
| non-planar rings: accepted | 16/16 | 8 |
| non-planar wrong rings: refused | 56/56 | 28 |
| rounded, rings of exact faces: accepted | 16/16 | 8 |
| rounded, OCCT pipe, arc profile: accepted | 8/8 | 4 |
| rounded, OCCT pipe, S profile: area **missed** | 0/8 | 4 |
| rounded, wrong OCCT rings in memory: refused | 44/44 | no file |
| rounded, kernel rings of nine pieces: accepted | 48/48 | 16 |
| rounded, kernel rings of two halves: refused | 24/24 | 8 |
| rounded, altered kernel records: refused | 56/56 | no file |
| rounded, whole rings from `sweep_sheet` | **0/48** | refused by the kernel |

No verdict differs from version 1. The S-profile pipe remains an original OCCT
miss. The rings of exact faces are different artifacts and do not replace it.

## 3. New: smooth rings between the samples

Version 1 looked between the frozen gate's samples only on the open control
parts. `candidate_offgrid.py` requires it of all 36 smooth targets: circle,
ellipse, spline and non-planar paths, and the ellipse with laws. Each is read six
ways: the kernel body, its native readings of AP214, AP242 and XT (49 by 49
samples), and original OCCT's readings of AP214 and AP242 (99 by 99). Positions
**and** oriented normals are held to the frozen budgets: 1e-9 for the kernel,
1e-6 for OCCT, 1e-5 for normals. Only the two ends are shared with the 1/64 grid.
The files must be, byte for byte, those the frozen fixture made in the same build.

| Group | As expected |
| --- | --- |
| whole rings from `sweep_sheet`: refused by the kernel | **0/216** |
| 72 open kernel parts, files identical to the frozen ones: accepted | 432/432 |
| OCCT rings for all 36 targets: accepted | 72/72 |
| wrong OCCT rings: refused | 144/144 |
| real kernel records with one fault put in: refused | 144/144 |
| the reference's own samples as a native record, mechanics only | 72/72 |

Half of the wrong rings carry bumps that vanish, with their slope, at every
multiple of 1/64. The frozen gate accepts all 72 of these files and measures at
most 4.2e-12. This gate refuses all 72: the 5e-6 bumps by position, the 9e-7
bumps, inside the position budget, by normals alone.

Rounded rings need no such addition: the rounded gate already samples positions
and normals off that grid, on every face.

## 4. What a candidate must pass

All three in candidate mode, on one build:

1. the frozen `referee.py`, unchanged: 88 target records;
2. `rounded_v2.py`: 48 target records;
3. `candidate_offgrid.py`: 216 target records.

Every group has an exact record count. A refused or missing target counts as six
failed readings and cannot be left out. In prerequisite mode the reports say
`candidate_accepted: false`. Candidate mode exits 1 today for both new gates.

`verdicts.py` tests that verdict with **stand-ins, which are not kernel results**:
OCCT rings for the smooth targets, the kernel's nine-piece rings for the rounded
ones. Candidate mode passes when all are right. It fails when one target is
refused, one file has bumps, one ring crosses the joints, or one AP242 file is
really AP214 (9/9 cases).

## Limits

Dense samples are not whole-surface proofs. OCCT reads STEP only; XT is checked
by the native reader. Non-planar rings rest on the closing rule that version 1
defines: the closing angle is spread in proportion to the path parameter. The
synthetic native fields test the gates and are never agreement with the kernel.

`results/` holds the complete reports and uncropped logs of the final run.
A second run gave the same fixture files and the same three reports, apart from
the time OCCT writes into its headers and the order of four closing-angle rows,
which version 1 takes from a set. The frozen fixture, run again, matches all 641
of its pins. `freeze.json` pins every file here and the raw archive, and counts
the repeated files that archive leaves out.
