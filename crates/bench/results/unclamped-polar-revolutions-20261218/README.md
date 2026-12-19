# Unclamped active-domain pole revolutions

Published frozen baseline 7781354, before production edits. Twenty-four cases vary scale, profile direction, one/two endpoint poles and polynomial/rational weights. All baseline bodies construct and pass current topology checking, and all 24 STEP supports pass independent exact-conic/B-spline geometry and OCCT validity checks. However, they carry two physical edges and extra vertices instead of zero/one ring with zero vertices. Physical-boundary acceptance is 0/24. The compiled positive regression fails with two edges instead of zero.

The active B-spline domain is [0,1], with storage knots extending beyond it. Its endpoint positions lie on the axis although the exterior control columns do not. The topology classifier deliberately requires clamped support ends. The narrow correction should clamp the nonperiodic meridian to its valid domain before revolving, preserving the input and its geometry/weights/parameters. No new collapse tolerance, global certificate, solid or offset claim.

Fixed budgets remain 1e-6 position, 1e-7 relative area and normalized derivative controls, 1e-9 quadrature convergence. Independent SciPy evaluates the original unclamped rational basis, not native/STEP control points. Baseline exports are OCCT-valid; do not claim this is invalid-STEP recovery. Full source/wheel/prior gates remain required.
