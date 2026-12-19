# Source-directed section charts for folded blend rails

Frozen source `efa0406bbdb489f3db67377668ccf0530b780c07` on published release `e1c2a45e8ab50d95c989dcc4106696f6c0fe2559`. Scope: blend/network.rs, blend/network/split.rs and its private atlas helper, plus blend/variable/spline/rail.rs. All other parked fillet prototypes remain separate; mass candidate 57e8ff4 is clean and unchanged. No Onshape calls.

A regular offset intersection can fold over the endpoint chord. The centre continuation now uses bounded local transverse charts when the chord's endpoint orientations disagree. The original edge supplies branch direction; an unoriented connector must identify one bounded route. The inherited arc extent, correction/contact/offset/branch/work limits remain. Each join has explicit C1 parameter scaling and a matching fitting knot. Strip forward-motion checks use the same local chart direction. Analytic plane/cylinder tests cover geometry, out-of-order queries, C1 joins, ambiguous-route rejection and inherited longer-route selection at three scales.

An end-to-end transformed-cylinder regression exposed an earlier rail-map rejection: adding a parameter origin collapsed two distinct controls in a six-ULP interval. The identical strict Bezier monotonicity criterion is now evaluated relative to the segment origin, matching existing map evaluation. No knot snapping, stored-geometry, endpoint-jet, numerical or work-limit change. A compiled red/green regression and independent 80-digit calculations support the correction. The full body passes native topology, closed-mesh and smooth-contact checks at the original pose and rotated/translated scales 0.5 and 2.

Before final validation, one spent development case changed from blend rejection to valid native STEP/XT and independent OCCT exchange. Those measurements, failed prototypes and transformed-regression diagnostics remain separate from final scores. Source 1cdd18b on 919ca75 passed 1,202 Rust tests before main advanced; source 2c234f5 on ebabc75 passed 1,204 before the agreed handoff pause. Both runs are archived and excluded from final acceptance. Every gate, wheel, control and pair below was rerun after the final release/rebase. Fillet production and regression bytes were preserved by rebasing.

Registration: seed 3599929116218434414, plan SHA-256 `a52d4bc8f2028162cd2addb2df071f2368ffef690eb26be21fcb4aaa7c4ac301`, frozen before production edits. There are 36 distinct cases (24 mixed/12 convex), with zero overlap against 552 seen inputs and 144 other unopened registered inputs. Confirmation opens only after full gates, independent controls, positive paired development gain with zero regressions, and the current-main guard. Source remains frozen after opening.

| Population | Published baseline | Candidate | Coverage | Pass regressions |
| --- | --- | --- | --- | --- |
| Seen prior cases | 450/552 | 451/552 | 552/552 | 0 |
| Fresh mixed | 12/24 | 13/24 | 24/24 | 0 |
| Fresh convex | 11/12 | 11/12 | 12/12 | 0 |

All 36 fresh cases have 72 paired measurements. No missing results or exclusions; failures and timeouts remain in denominators. Native deadline 90 seconds, six workers and original native/XT/STEP/OCCT scoring remain unchanged. This measures offline OpenKernel acceptance with independent exchange checks. Status transitions and coverage are recorded in final-audit.json.

Remaining fresh limits: eight mixed blend rejections and three mixed blend timeouts. One convex input fails source-primitive construction identically in both binaries; it remains in the 12-case denominator. These offline counts are not an Onshape or Parasolid parity score.

Fresh gains:

- `section-charts-confirmation-15`: 24.709207s; valid single solid, independent STEP relative volume error 5.55560060181209e-13.

Final validation: 1,206 Rust tests (zero ignored), 315 rebuilt-wheel Python tests (two existing skips), fmt and strict workspace/Python lints, 60 geometry controls, 72 exact imported-Boolean comparisons, all 27 published surfacing templates and 80 source-guarded wheel/referee steps. Cargo metadata verifies every model integration target; periodic-sweep controls run exactly once. Shared Cargo lock, four build/test threads and strict >20 GiB remain; minimum free 31.725948 GiB. No automatic shared-target cleanup was performed.

Full raw evidence, frozen binaries/wheel and exports: `/Users/amyzhou/Desktop/Code/openkernel/.referee/fillet-section-charts-efa0406-final`. All 5868 archived files were independently SHA-256 verified after APFS cloning; compiler targets alone are excluded. Compact evidence.tar.gz contains receipts, logs, patches and exact runners. The archive manifest identifies full artifacts.

Positive fresh mixed gain and zero pass regressions are demonstrated. Publication remains subject to the actual recorded fillet window and a final unchanged-main guard.
