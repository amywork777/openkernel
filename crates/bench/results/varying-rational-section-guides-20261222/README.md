# Guided lofts through sections with different denominators

Three quadratic rational arcs with middle weights .55, .9 and 1.25 are
genuinely different curves. Each is scaled by 1+.2v and translated by q(v), at
v=0, .5 and 1. The expected surface is the quadratic Lagrange blend of the three
Cartesian arcs plus q(v), written independently in the fixture and the referee.
Three guide modes (one polynomial, one rational, two rational), two scales, two
section directions and two poses give 24 cases. Every case also has a control
whose three arcs share the middle weight .9.

`baseline/` was recorded at fe863cb4 before any production change: all 24
varying cases were refused for unequal weights, and all 24 controls passed the
original OCCT referee in AP214 and AP242 (48 records).

The referee is OCP 7.7.2.0 `BRepGProp.SurfaceProperties_s(shape, props, 1e-12,
False)`, with a relative area budget of 1e-7, a position budget of 1e-6 and a
system length unit of 1000.

## Candidate

`common_denominator` in `lofting.rs` multiplies each guided section by the other
distinct section denominators, using the existing exact Bernstein product, and
certifies each rewritten section against its original with the unchanged 1e-8
complete-curve check. Unguided lofts and sections that already share a
denominator are returned untouched. All 24 varying cases and 24 controls pass
the original OCCT referee in both schemas (96 records, `candidate/`).

`logs/red/` holds the regression failing on the original code with exactly the
proportional-weight refusal. `logs/pipeline/` holds the unattended candidate run
and `logs/followup/` the run after the legacy test changes below.

## Domain expansion in four older tests

Four older tests each contained one assertion that unequal section weights are
refused. All four then failed on the candidate; the failures are preserved in
`logs/pipeline/legacy-tests-candidate.log` and the original sources in
`legacy/original-tests/`. In those fixtures the rails sit at u=0 or u=1, where
the changed weight does not move the section. `legacy-audit.py` evaluates the
supplied curves with its own Cox-de Boor code: every station, complete section
and complete rail is met to 4e-16. The surfaces pass the original referee in
both schemas (`legacy/candidate/`). Only those four assertions changed; the
fixtures now have geometric checks in `sheet_unequal_weight_guides.rs`, which
also refuses each fixture once a rail moves by 1e-4.

Three periodic fixtures with rails at u=.125 and .625 miss their middle section
by .016 to .018. They were refused before and still are.

## Limits

Balanced products give a common degree of p*2^ceil(log2 K) for K distinct
denominators, which is not the minimal p*K. A common degree above 16 or 2048
section controls is refused. Several rails on open sections double the degree
again. `growth/` is a diagnostic with five distinct quadratic denominators: one
rail gives degree 16, which OCCT reads as valid with the same area. Two rails
would need degree 32, above OCCT's maximum of 25. There the unchanged 1e-8
complete-curve certificate refuses the loft, although its rails are consistent,
so five or more quadratic denominators with several open rails are unsupported.
Rational guides
must still share proportional weights.
