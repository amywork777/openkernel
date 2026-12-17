# Finite scalar-field windows on trimmed spline supports

Baseline a827715 rejects all 24 cases because it requires the field and full NURBS support domains to match, even when the entire trimmed face is inside a smaller field window.

The fix accepts a contained field window that covers every trim control net, retains only source knots inside that window, and fits with the existing tolerance. It still rejects fields outside the finite support, fields that omit part of the face, and subwindows of loopless closed supports. Periodicity follows the finite fit window, not the original support.

Frozen cases cover two scales, both orientations, three windows (interior, low end, high end) and two support types (a multispan cubic ruled spline and a periodic cylinder-like fitted spline). Sources are STEP-imported before offset. Results are checked through native STEP and XT readbacks. Rust also exercises nonuniform source spans at three scales, input preservation and invalid windows.

The independent OCCT referee checks valid single-face STEP, orientation, 899 normal-displacement points, and native/OCCT area against adaptive Gauss-Kronrod differential-area quadrature of the independently read source and bilinear field. Position remains 1e-6, relative area 1e-7 and quadrature convergence 1e-9. These regular examples do not certify global nonintersection.

The preliminary fixed-order referee did not converge on two sharply varying cubic normal fields. It was replaced by SciPy adaptive integration on each actual source span, checked at 1e-10 and 1e-12 tolerances. The 1e-9 convergence and 1e-7 area budgets are unchanged.
