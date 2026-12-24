# Closed-path sheet sweeps: candidate results

Source `6233ba360bb8baf193f931590cf017b375d39ff9`, clean tree, one build. **Not
accepted: the frozen gate fails, 72 of 88 target records.** The other two gates
pass. No fixture, referee, budget or pin was changed.

| Gate, candidate mode | Targets | Exit |
| --- | --- | --- |
| frozen `referee.py` on the frozen fixture's output | **72/88** | 1 |
| `rounded_v2.py` | 48/48 | 0 |
| `candidate_offgrid.py` | 216/216 | 0 |

## The miss

All 16 missing records are the eight split rounded rings, read as AP214 and
AP242: `STEP read failed`. The files do not exist. The frozen fixture writes STEP
and XT only for bodies of one face (`closed_path_sheet_sweeps.rs`, line 182),
while the rounded gate refuses any face that crosses a curvature jump. With the
frozen fixture as it is, no kernel can pass both gates. Its referee does provide
for rings of several faces; the fixture never hands it one. The fault is in the
fixture, was there when it was frozen, and showed only once a ring was made.

`assemble.py` is a **diagnostic, not the frozen gate's result**. It links in the
files that the supplement fixture wrote for the same eight rings from the same
source and build, after checking that both fixtures report the same area and
topology counts. The unchanged referee then passes 88/88. Whether that may count
is a decision for review.

## Largest errors on kernel targets

| Gate and reader | Position | Normal | Relative area |
| --- | --- | --- | --- |
| budget: kernel / OCCT | 1e-9 / 1e-6 | 1e-5 | 1e-7 |
| frozen, kernel samples | 3.1e-11 | | 1.2e-11 |
| frozen, OCCT | 3.1e-11 | 2.5e-9 | 1.0e-8 |
| rounded, kernel readers | 2.7e-11 | 6.4e-9 | 2.2e-12 |
| rounded, OCCT | 2.7e-11 | 6.4e-9 | 3.3e-12 |
| between samples, kernel readers | 7.0e-11 | 6.9e-9 | |
| between samples, OCCT | 7.2e-11 | 7.6e-9 | |

## Controls and negatives

Frozen parts 288/288 and revolved rings 16/16; the four must-refuse cases, the
whole-turn twist and the closed profile are refused, each for its own reason.
Rounded: pieces 48/48, halves refused 24/24, wrong OCCT rings 44/44, altered
records 56/56, exact-face rings 16/16, OCCT arc pipe 8/8. Between samples: open
parts 432/432, OCCT rings 72/72, wrong rings refused 144/144, altered records
144/144. Non-planar references 16/16 and 56/56. Frozen self-test 10/10.

Kept as misses: OCCT's S-profile pipe 0/8, the original one-span and sliver
artifacts of version 1, and 8 of 16 records of halves across curvature jumps
(described there, never required). Synthetic stand-ins are gate mechanics only.

All 640 STEP, XT and sample files of the frozen baseline are byte-identical, so
the open sweeps are unchanged. Two builds gave identical fixture output.

## Files

`launch.py` ran the gates and `reg.py` the kernel's sheet, sweep, loft, mass and
mesh tests. `mutate.py` broke the source in five ways; the new tests noticed
each. The kernel tests: 60 files, 230 passed, none failed or ignored.
`identity.py` checks pins and byte identity: of the baseline's pinned files only
the three production files this change edits differ. `gate-6.log` and
`frozen-first-attempt.log` are the failing frozen runs, uncropped.
`proposed-validation.json` is a proposal: nothing in it was launched.
Dense samples are not whole-surface proofs. OCCT reads STEP only.
