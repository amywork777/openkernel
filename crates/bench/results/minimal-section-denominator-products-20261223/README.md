# Minimal-degree products for section denominators

Five sections with five distinct quadratic denominators and two or more open
rails were refused at fdcb404f, although their rails are consistent. The
balanced denominator products there align every factor to one degree, so five
quadratics reach degree 16 instead of 10, and the rail correction then doubles
that to 32. OCCT reads at most degree 25, and the unchanged 1e-8 complete-curve
certificate already refuses the degree-32 surface.

## Frozen baseline

`crates/bench/examples/minimal_section_denominators.rs` records every outcome
without failing on refusals. `freeze.json` pins the fixture, the referee, the
production sources, the fixture binary, OCP and the budgets. It was committed
before any production change.

There are 24 target cases: six modes in four frames. The frames combine scale
(.01 or 1), section reversal and an oblique rigid pose so that every pair of
settings occurs.

| Mode | Sections | Rails |
| --- | --- | --- |
| 0 | Bezier arcs | two polynomial, at the ends |
| 1 | Bezier arcs | two rational, at the ends |
| 2 | Bezier arcs | two polynomial, interior |
| 3 | Bezier arcs | three polynomial |
| 4 | splines with different knots and multiplicities | two polynomial, at the ends |
| 5 | the same splines | two rational, interior |

Each rail has its own deformation, which vanishes at the section stations. The
target 25 is the original growth diagnostic with two rails. Every target has two
controls: the same rails over one shared denominator, and one rail over all five
denominators. Eight more records measure six to nine denominators; they are
measurements, not acceptance cases.

`referee.py` writes the expected surface from constants alone: explicit quartic
Lagrange blends of SciPy B-spline sections, plus the path and the rail
deformations. The growth records instead use SciPy's own interpolating spline
solve. Its areas come from two Gauss orders and agree with nested adaptive
quadrature. The original referee settings are unchanged: OCP 7.7.2.0
`SurfaceProperties_s(shape, props, 1e-12, False)`, relative area 1e-7, position
1e-6 and system length unit 1000. Position is checked on a 65x33 grid and on 257
points of every section and rail. Those are dense samples, not proofs; the
kernel's own certificate bounds complete section and rail curves by control
hulls.

Baseline result: 0 of 50 target records pass (all refused), and all 50
shared-denominator and 50 one-rail records pass in AP214 and AP242.

`logs/smoke` holds a first run whose spline sections had a real crease at a
double knot; XT readback rightly rejected those surfaces, controls included. The
fixture now uses a smooth double knot. `logs/baseline` stopped at a lint error
in the fixture. `logs/baseline2` is the frozen run.

## Candidate

Two production steps, committed separately:

1. `minimal_product` multiplies two polynomial splines exactly at the sum of
   their own degrees, over the union of their breaks. `product_tree` uses it, so
   K distinct denominators of degree p give degree K*p. The size guard computes
   that actual degree and control count with checked arithmetic; its limits stay
   16 and 2048. This step alone passed 9 of 25 targets
   (`logs/product-tree-only/`). The other 16 were still refused by the unchanged
   certificate, because the rail correction doubled degree 10 to 20.
2. When sections have been rewritten over a common denominator, their rail
   corrections use the same minimal product, in both the polynomial and the
   rational multiple-rail paths. Two rails now give degree 11 and three give 12.
   Sections that already share a denominator, unguided lofts, networks and Coons
   patches keep the original product.

| Records (AP214 and AP242) | Baseline | Candidate |
| --- | --- | --- |
| targets | 0 / 50 | 50 / 50 |
| shared denominator, same rails | 50 / 50 | 50 / 50 |
| five denominators, one rail | 50 / 50 | 50 / 50 |

The largest candidate errors are 1.3e-12 in relative area and 2e-13 in position.
Every moved rail in the fixture is refused.

`candidate-comparison.json` compares output bytes. All 75 shared-denominator
files here and all 72 in the earlier three-denominator evidence are identical.
Files from sections with different denominators change, because their degree is
lower or their products run in a smaller space. `earlier-fixtures/` holds the
original referees rerun on those changed outputs: all 96 three-denominator
records pass, and so do the four older unequal-weight fixtures, while the three
that miss a station are still refused.

## One older assertion now fails

`only_distinct_denominators_raise_the_section_degree` in
`sheet_varying_rational_sections.rs` expects degree 16 for five quadratic
denominators. The degree is now 10. The test is left unchanged and failing.
`proposed-old-test-change.diff` is the one-number change it needs;
`logs/degree-audit/` runs that file with only this number changed, including its
section checks.

The earlier growth check also records that the two-rail case is refused. That is
no longer true, and neither that evidence nor any gate has been edited.

## Limits

- Six, seven and eight quadratic denominators with one or two rails also passed
  the referee here, on one geometry each. Nine are refused by the degree limit.
- The degree limit applies before the rails are added, so an accepted surface can
  have a u degree above 16. Rational rails also add degree along v.
- Splines with internal breaks keep full multiplicity at every break.
- Rational rails must still share proportional weights.
