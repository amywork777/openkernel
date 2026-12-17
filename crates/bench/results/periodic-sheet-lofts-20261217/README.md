# Periodic section sheet lofts

The Rust `loft_sheet` and `ruled_sheet` APIs can join periodic NURBS
section rings without adding a physical seam or caps. Previously the sheet
loft entry point rejected every periodic section, although the geometry skin
already supported them. The sheet builder also incorrectly required a
nonperiodic rectangle. The new builder retains the periodic support and uses
only its first and last section rings as boundaries.

This is a Rust API milestone. Python's Bezier-control-polygon loft interface
is unchanged and does not expose arbitrary periodic NURBS sections.

## Frozen comparison

`baseline-cases.json` was generated on published `9d86434`, before production
edits. All 24 cases were rejected. The cases cover two scales, both consistent
section directions, three shapes (cylinder, cone, wandering tilted ellipse),
three/five sections, and explicit nonuniform section stations.

```sh
cargo run -p openkernel-bench --release --locked --example periodic_sheet_lofts -- .referee/periodic-sheet-lofts
/usr/bin/python3 crates/bench/results/periodic-sheet-lofts-20261217/referee.py
```

The generator also checks native STEP and XT readbacks, one sheet face, two
ring edges, no vertices, and unchanged area. Independent OCCT checks STEP
validity, one nonsolid face, exactly two physical boundary edges, positions
throughout the patch and at every prescribed station, seam first derivatives,
and area. The oracle evaluates standard rational quadratic circles with
SciPy and the fixture's explicit quadratic section motion, not OpenKernel's
loft implementation. Cylinder and cone areas have an additional closed-form
check. Area quadrature is confirmed at orders 12 and 16.

Budgets remain position `1e-6`, normalized first-derivative/seam errors `1e-7`,
relative area `1e-7`, and quadrature convergence `1e-9`. The Rust exporter
declares metres; OCCT transfer is explicitly configured to return metres.
OCCT can heal a chart seam into two repeated edge uses; these are distinguished
from physical boundaries using the incident face's seam-pcurve test. Initial
referee attempts incorrectly counted those uses and used OCCT's default
millimetre output. Those observation mistakes were corrected before final
validation; no geometry tolerance was relaxed.

Rust regressions also cover exact ruled cylinder/cone area, differing section
degrees/knots, default stations, preserved inputs, and invalid mixed periodicity,
bad stations, zero degree, and unsupported periodic guides. Unguided lofts
require all sections to have consistent periodicity. Directions and chart
seams are explicit inputs, not automatically aligned. Guided periodic lofts,
caps, arbitrary topology, and a global self-intersection certificate are not
claimed. General section interpolation does not ensure fairness or injectivity.
