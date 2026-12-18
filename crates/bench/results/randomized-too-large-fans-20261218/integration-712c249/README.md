# Trimmed intersection-rail continuation

Validated source `834be6add73c06b11bf1c05a4a11409a0df44157` is based on published `712c249c1154718c1fe546a76aeb489b206fbfa2`. All six local commits rebased without patch changes before final gates. The original registration remains unchanged: seed 2440234406728083712, plan SHA-256 `6b01e365891d03092d7ba2cf3bb51eddf1cdc494b22f4aab5c3ec68ab4eba2a5`. The fresh holdout was opened only after every source, wheel, prior and independent control passed and a current-main fetch guard succeeded. No code changed after opening.

The next TooLarge class contained 14 rolling-surface fitting failures. Stops could extend a trimmed intersection rail across a native chart join absent from the local parameter map, creating apparent speed kinks and excessive refinement. The general fix continues the local chart map over the existing stop-search range and sums physical distance across those joins for variable-radius balls. It preserves the underlying intersection geometry, interior map, stop bound, tolerances, fit budgets and final geometry guards. Production changes are limited to `blend/variable/spline.rs`, `spline/rail.rs` and `spline/fan.rs`. Two new analytic regressions cover extended jets and the radius law, including scale, reversal and periodic seams.

| Population | Published baseline | Candidate | Coverage | Regressions |
| --- | --- | --- | --- | --- |
| Prior development controls | 321/408 | 328/408 | 408/408 | 0 |
| Fresh mixed confirmation | 18/24 | 19/24 | 24/24 | 0 |
| Fresh convex controls | 10/12 | 10/12 | 12/12 | 0 |

All 36 fresh cases have both results: 72 fresh measurements, no missing results or exclusions. The two invalid convex source primitives remain failures in the denominator. Fresh mixed failures are four blend rejections and one independent volume-comparison failure. The original 90-second native deadline, six evaluation workers and unchanged native/XT/STEP/OCCT scorer apply throughout. Prior results remain separate from fresh confirmation.

The fresh gain is `too-large-confirmation-23`, a six-cone mixed fan. Published main returns TooLarge; the candidate completes in 6.813167209 seconds, passes native topology/contact/mesh and XT checks, and yields one independently valid STEP solid with relative volume error 9.209008182011856e-11 under the unchanged 1e-8 limit. This is synthetic fan validation against published OpenKernel, with independent exchange checks.

Final gates: fmt; strict workspace and Python Clippy in both configurations; 1,187 Rust tests with zero ignored; 315 rebuilt-wheel Python tests with two existing skips; 60 native/XT/STEP/OCCT geometry controls; 72 exact imported-Boolean comparisons; and all 21 current surfacing templates represented by 68 fresh guarded wheel/exchange/control steps. The retained periodic-sweep generator/referee is explicit and passed once. Every prior pair passed the regression gate. Minimum observed free disk was 22.964581 GiB; all builds used the shared lock and at most four jobs.

Earlier diagnostic and development runs remain historical. The development OCP missing-module attempt and its cached-export correction are preserved. Two preparation-only stops (main advancement and reused historical case labels) launched no final geometry; phase-qualified IDs and 408 distinct geometry inputs were verified before the final run. No scoring or selection changed.

Full immutable raw evidence, exported geometry, frozen executables, wheel and logs are archived at `/Users/amyzhou/Desktop/Code/openkernel/.referee/fillet-too-large-834be6a-final`. Every archived regular file was independently SHA-256 checked against its source. Disposable compiler targets are explicitly excluded. `evidence.tar.gz` contains the compact validation receipts and exact runners; `archive-manifest.json` identifies every full artifact. No Onshape calls were made.

The actual published coordination record still assigns Sheets the window. This milestone is local and publication is held until an explicit handoff. Any later integration must preserve the frozen evidence and satisfy the current-main validation rules.
