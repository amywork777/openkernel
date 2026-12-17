# Closed nonconstant torus fields

The published baseline rejects all 24 frozen cases. Smooth nonconstant displacement is already fitted successfully, but reconstruction rejects the empty trim list of a complete torus. The fix retains a loopless face when the fitted support is doubly periodic.

Cases cover two sizes, both orientations, two shifted charts and fields varying in one or both parameters. Both positive and negative displacement are included. Source and output use native XT and STEP roundtrips.

The independent OCP referee checks one valid face and no solid, retained orientation, 323 independently evaluated normal-displacement points per case, and native plus OCCT surface area against independently integrated radial-graph geometry. Quadrature orders 128 and 160 must agree to relative 1e-11. Fixed budgets remain position 1e-6 and relative area 1e-7.

Rust tests add posed supports, rational scalar fields, metadata, resolution, periodic flags and unchanged input. Python tests require rejection of partial coverage, collapse and incompatible seams.

This is not a global self-intersection certificate, complete sphere pole support, general variable-offset parity, or a thickening claim. Full integration evidence is recorded separately.
