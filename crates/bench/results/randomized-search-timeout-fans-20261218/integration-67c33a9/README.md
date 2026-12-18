# Bounded spline searches above the grid-cache limit

Frozen source `9883d0a96a7a51b6f702032442e443ebe286f45a` on published `67c33a9c44a97fb78ec43da58067efd6ae897408`. The separate search candidate contains no parked mass/cap/guide code. The mass candidate57e8ff4 and its exact imported-Boolean equality guard remain unchanged. No Onshape calls.

The six seen blend-search stalls repeatedly sampled4.7–12.5million-point grids above the existing4,194,304-point cache budget. Production retains restricted control hulls only when their controls fit that same budget, culls original seed-grid patches conservatively, initializes the distance bound from the nearest control box, and batches small patch evaluations with the existing evaluator. Original samples, row-major ties, local refinement order, knots and numerical/work limits are unchanged. The ordinary retained-grid path stays in use for smaller grids. A compiled-red/green rational short-span regression ensures sample hulls include active controls at actual rounded endpoints; no snapping is used.

Earlier development: cache-only attempt01 stayed0/6; refined attempt02 reached native validation/exchange in all six, with4/6 complete passes in46–50seconds and two remaining90-second exchange timeouts. Those are seen development results, not fresh or final evidence. Four focused general tests cover exhaustive folded rational seeds, transformed caches, periodic seams, large-grid projection and actual rounded endpoints. Initial test ownership compilation failure and a preparation-only probe-directory collision are retained. Pre-holdout validation sourcee8d369e was stopped for the endpoint review and excluded entirely; all final gates were rerun on the source above.

Registration: seed6803251608119249504, plan SHA-256 `012b4b1dd4a88b1537208fac2b1e43983d40a5de648ac05e2d1b3bd3639ce377`, frozen before production edits.36 distinct cases (24 mixed/12 convex), zero overlap with480 prior inputs or36 unopened parked-mass inputs. Confirmation opened only after every full gate, independent control and paired prior replay passed and the main fetch guard matched. Source stayed frozen after opening.

| Population | Published baseline | Candidate | Coverage | Pass regressions |
| --- | --- | --- | --- | --- |
| Seen prior controls | 389/480 | 393/480 | 480/480 | 0 |
| Fresh mixed | 19/24 | 20/24 | 24/24 | 0 |
| Fresh convex | 11/12 | 11/12 | 12/12 | 0 |

All36 fresh cases have72 paired measurements; no missing results or exclusions. Source failures and timeouts remain in denominators.90-second native deadline, six workers, unchanged native/XT/STEP/OCCT scorer. Every status transition and failure-latency change is in final-audit.json. This is offline comparison with published OpenKernel and independent exchange checks, not fresh Parasolid parity.

Fresh gains:

- `search-timeout-confirmation-09`: 54.462540s, independent STEP volume error 1.48621270677103e-11; valid single solid.

Final validation:1,193 Rust tests, zero ignored;315 rebuilt-wheel Python tests, two existing skips; fmt and strict workspace/Python Clippy in both configurations;60 geometry controls;72 exact imported-Boolean comparisons; all22 published surfacing templates represented by70 source-guarded wheel/exchange steps. Retained periodic sweeps ran once. Shared Cargo lock/max four jobs and strict>20GiB preserved; full-run minimum22.817665GiB.

Full raw evidence, frozen executables/wheel and exports: `/Users/amyzhou/Desktop/Code/openkernel/.referee/fillet-search-timeout-9883d0a-final`. All5219 archived files were independently SHA-256 verified; only disposable compiler targets excluded. Compact evidence.tar.gz contains receipts, raw logs, patches and exact runners. Archive manifest identifies full artifacts.

Positive fresh mixed gain and zero pass regressions are demonstrated. Publication remains held for Sheets; this receipt does not hand off the window.
