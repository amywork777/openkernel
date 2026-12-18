# Timeout-class fillet milestone: validated, publication held

Frozen source `6117e1ab66fa9bb41eff2743db9dcfb042235837`, freshly built published baseline `991b20dce24997dddcc2677e52a38a8c60851f38`. Full validation and the unchanged fresh confirmation passed. No fillet code was pushed: actual COORDINATION still assigns Sheets the publication window. A subsequent explicit handoff and unchanged-main guard are required; any new main code requires rebase and full revalidation.

## General failure class and change

The ten spent mixed misses classified as four blend timeouts, three TooLarge rejections, two invalid sources and one unsupported edge. Timeouts were the most common individual class. Profiling identified repeated spline work: constant-radius stations unnecessarily integrated partial rail length; smooth seams discarded existing support parameter traces; the projection-cache estimate counted repeated knots as nonempty spans.

The fix skips only distance-dependent radius work for exactly equal radii, reuses recognized support traces with the existing point-gap and normal checks, and sizes the existing cache from actual nonempty spans. The sample grid, cache cap, projection predicates, continuation checks, fit tolerances and budgets stay unchanged. Exact Boolean mode remains default. No case IDs or stored outcomes enter production code; neither unpublished zero-gain projection patch is included.

## Fresh confirmation

| Population | Published baseline | Candidate | Gains | Regressions |
|---|---:|---:|---:|---:|
| Mixed | 15/24 | 16/24 | 1 | 0 |
| Convex | 11/12 | 11/12 | 0 | 0 |
| Total | 26/36 | 27/36 | 1 | 0 |

All 36 preregistered cases and 72 paired measurements are present; zero missing or excluded. Seed `8181134624735963125`, IDs, denominator, original evaluator, six workers, 90-second native deadline and thresholds are unchanged. The holdout was first opened only after full source, wheel, prior/import/exchange/surfacing controls, retained periodic sweeps and a fresh main fetch guard. No candidate edits followed opening.

Fresh gain `timeout-class-confirmation-21` completed in 11.925177209 seconds versus a 90.007433791-second baseline timeout. OCCT independently read one valid solid, with relative volume discrepancy 5.65355452101678e-11, under the unchanged 1e-8 budget. Mixed timeouts fell from four to one; two additional timeouts became explicit rejections, which still count as failures. Remaining candidate mixed failures are six blend rejections, one timeout and one source Boolean failure. One convex source-primitive failure also remains in the denominator. These are finite offline generated-fan and STEP-readback results, not Parasolid fillet parity.

## Prior controls and gates

Separate prior replay: baseline 292/372, candidate 294/372, two gains and zero regressions across all 744 measurements. Source-validity flags match in every pair. The two known recovered cases completed in 12.086 and 16.384 seconds versus 90-second baseline timeouts. These prior gains are not fresh confirmation.

- 1,183 Rust tests, formatting, strict workspace default/all-feature Clippy and release build passed.
- Both strict Python Clippy configurations, a fresh isolated wheel with extension-hash verification, and 315 Python tests passed; existing 2 skipped.
- All 60 native/XT/STEP/independent OCCT controls passed; all 72 imported Boolean results match fresh baseline exactly.
- All 64 source-guarded surfacing steps, covering every exchange/control command in published 19-batch Coons templates, passed. The retained two-command periodic-sweep supplement also passed.
- Shared Cargo lock, maximum 4 build jobs and strict >20 GiB free disk were retained. Minimum observed free space during validation: 20.806797028GiB. No Onshape calls.

Old-base 02c774f results and the interrupted surfacing invocation remain archived and excluded from final acceptance. Two previously missing unpublished prior plans are preserved byte-identically in the parent receipt's `prior-plans`; their original commits and hashes are recorded. No completed failure was silently rerun or removed.

## Evidence

`result.json` has exact phase totals and statuses. `evidence.tar.gz` includes raw numerical rows, logs, frozen metadata, referee reports and all harness scripts; SHA-256 `eeeda0c9435c66f70ae2a9eb7b1a65f22c17ddce6d378bdd149c9ae7e87f2291`. `artifact-manifest.json` hashes the full raw evidence and executables.

Durable full archive: `/Users/amyzhou/Desktop/Code/openkernel/.referee/fillet-timeout-6117e1a-final`. All 4,337 files (1,386,525,710 logical bytes) were preserved as independent-inode APFS copy-on-write clones and verified by SHA-256, including the frozen executables and STEP/XT artifacts. Compiler targets are excluded. Every disposable compiler executable removed for disk headroom had either an independently frozen current copy or a separately verified identical historical frozen copy; receipts are retained.
