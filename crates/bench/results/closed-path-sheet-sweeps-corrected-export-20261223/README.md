# Closed-path sheet sweeps: corrected-export fixture

Source `3c6fa1b0b1fffaaa28916f9708e7b2ae0962d751`, clean tree, one build, fresh
outputs, no links. All three gates pass, the frozen one **only on the corrected
export fixture**. The original fixture still fails and stays on record.

| Gate, candidate mode | Targets | Exit |
| --- | --- | --- |
| frozen `referee.py`, original fixture | **72/88** | 1 |
| frozen `referee.py`, corrected-export fixture | 88/88 | 0 |
| `rounded_v2.py` | 48/48 | 0 |
| `candidate_offgrid.py` | 216/216 | 0 |

The first candidate run, its 72/88 and its linked diagnostic are in
`../closed-path-sheet-sweeps-candidate-20261223/`, unchanged. Nothing linked is
used here.

## The corrected fixture

`closed_path_sheet_sweeps_v2.rs` is a copy of the frozen fixture with one hunk
changed: it exports every accepted body, where the original exported bodies of
one face alone. The guard on samples and chart metadata is kept.

```diff
-            // Two-face workarounds are described by their counts and area only.
-            let exchange = (counts(body)[0] == 1)
-                .then(|| exchange(body, out, stem).err())
-                .flatten()
-                .map(|e| e.to_string());
+            // Every accepted body is exported; one-face bodies are also sampled.
+            let exchange = exchange(body, out, stem).err().map(|e| e.to_string());
```

| File | SHA-256 |
| --- | --- |
| original fixture | `888ab1f0a8c5583f606679ac0c85acb2e829983b8aa31d0a782db32891a42404` |
| corrected fixture | `6713a33c0f367d1c47c373b7aad3c47249666077a7385b1dae4ac187740ff887` |
| frozen `referee.py`, unchanged | `ba6be7e5db25e255d7d70864b24bc02933bbf1420d30d13e49ebb6e840c167e5` |

`exports.py` checks, and `results/exports.json` records:

- `cases.json` is byte-identical, so every metric, count and acceptance is too;
- all 785 files of the original fixture are byte-identical in the new output;
- there are 78 new files and no others: AP214, AP242 and XT for the eight rounded
  rings and for the 18 sewn controls, which the original left out as well;
- each new STEP file declares the schema in its name;
- the fixture's own `exchange` reads all 78 back natively, topology, counts and
  area, without an error. XT has no other reader here.

The other 392 records of the referee are equal between the two fixtures.

## Largest errors on kernel targets

| Gate and reader | Position | Normal | Relative area |
| --- | --- | --- | --- |
| budget: kernel / OCCT | 1e-9 / 1e-6 | 1e-5 | 1e-7 |
| corrected export, kernel samples | 3.1e-11 | | 1.2e-11 |
| corrected export, OCCT | 3.1e-11 | 2.5e-9 | 1.0e-8 |
| rounded, kernel readers | 2.7e-11 | 6.4e-9 | 2.2e-12 |
| rounded, OCCT | 2.7e-11 | 6.4e-9 | 3.3e-12 |
| between samples, kernel readers | 7.0e-11 | 6.9e-9 | |
| between samples, OCCT | 7.2e-11 | 7.6e-9 | |

The frozen referee holds a rounded ring to the rounded rectangle's distance and
height; `rounded_v2.py` is the gate that also holds it to position along the
path, normals, edges and the area of each piece. Dense samples are not
whole-surface proofs.

Kept as misses, as before: OCCT's S-profile pipe 0/8, and 8 of 16 records of
halves across curvature jumps, which were never required.

## Paths that cross themselves

`sweep_sheet` accepts a closed path that crosses itself. It does not refuse on
`sheet_self_intersections`, because that screen also reports sound sheets:

- A ribbon slanted across a simple plane curve cannot meet itself: points of one
  height share one small offset. Of 24 such ribbons a hundredth as wide as their
  path, the screen reported 16 at a chord of 1/50 or 1/200 of the section, 10 at
  both. Of 24 a tenth as wide again it reported all, 21 at both chords
  (`screen/probe2.log`, kind 3; four scales, one turned pose).
- The same ribbon can pass in one pose and be reported in another. Scale and
  chord matter too, and a finer chord is not safer (`screen/probe3.log`).
- The reports lie at a vertex shared by thin, nearly coplanar neighbours, a
  little beyond the distance the screen allows for shared geometry. Its own
  documentation warns of false reports near tangencies.
- `certify_sheet_injective` leaves every closed band tried unresolved, sound ones
  too, so it cannot clear a false report.

Every true crossing tried was reported at both of those chords. So the documentation of `sweep_sheet` now
tells callers to look for crossings themselves. Tests hold the check to strands
0.55 and 0.65 apart under a section 0.6 high, and hold the sweep to accepting
sound narrow bands. Refusing when the screen reports at two chords fails that
last test (`screen/refusing-on-the-screen.log`).

`screen/probe2.log` is a smaller rerun; a first, larger run was stopped as too
slow, with no results.

## Files

`launch.py` ran the gates. `reg.py` ran 60 kernel test files: 232 passed, none
failed or ignored. `results/summary.json` recomputes counts and maxima from the
records. `results/artifact-sha256.json` pins every fixture output.
`compare.py` finds the other three reports equal to the first candidate's in every
measurement and verdict; OCCT's own files hold the time and differ in hash.
