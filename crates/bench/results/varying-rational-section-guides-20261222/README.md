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
