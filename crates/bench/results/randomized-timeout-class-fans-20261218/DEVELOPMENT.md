# Timeout-class investigation

The spent projection confirmation had ten mixed misses: four blend timeouts,
three TooLarge rejects, two OutsideSizeBox source failures, and one unsupported
curve reject. The most common individual class was timeouts. This candidate
starts from published aa80f67 and excludes the two unpublished zero-fresh-gain
multiple-carrier/projection patches.

Profiles of all four timeouts identified repeated rail integration during
constant-radius fitting. After eliminating that redundant work, later profiles
identified repeated global inversion of certified spline seams and rejection of
small projection caches because repeated knots were counted as nonempty spans.
The three general changes preserve the radius law, fitting budgets, projection
cache limit, support-distance predicates, and normal/contact thresholds:

- Constant-radius stations do not reintegrate arc length for a zero radius rate.
- Recognized spline seam parameter traces supply their verified support branch;
  other curves retain the original inverse search.
- Projection cache eligibility counts actual nonempty knot spans, matching the
  grid that would be stored. A degree-six 50-by-13-span regression previously
  exceeded the estimate despite storing only 127,400 samples; projection is
  checked against an analytic plane in three scaled and rotated poses.

The four original timeouts were replayed only as development diagnostics with
unchanged 90-second deadlines and the original native/XT/STEP/OCCT evaluator:

| Spent case | Result | Native seconds |
| --- | --- | --- |
| projection-confirmation-10 | blend rejection | 44.750 |
| projection-confirmation-15 | pass | 12.211 |
| projection-confirmation-16 | blend timeout | 90.004 |
| projection-confirmation-23 | blend rejection | 5.417 |

One accepted result is independently valid, single-solid STEP with relative
volume disagreement 3.005e-11. These are development results, not fresh gains.
Two fitting rejections and one timeout remain. Timing was collected on the
shared Mac while other validation was active; it is not an isolated benchmark.

The new 24-mixed/12-convex holdout was preregistered before production edits and
remains unopened. Its plan, seed, distribution, deadlines, scoring and full
source-failure denominators are unchanged. All 372 previous cases remain prior
controls. Publication requires positive fresh mixed gain, zero regressions,
current-main integration, every required gate, and an explicit subsequent
release of Sheets' publication window.

All initial profiles, intermediate diagnostics, and the never-publish trace
checkout remain archived locally. No Onshape calls or proprietary material were
used. The corrected missing-PATH focused-run setup attempt is preserved and
excluded from final evidence; no measurement ran in that attempt.
