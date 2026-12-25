+++
title = "A teddy bear's middle rounded, convex edges first"
tags = ["fillet", "corner", "mixed", "concave", "sphere", "order"]
origin = "Blake Courter, GrabCAD Teddy Bear Collection (2012); the 'female' case"

[volume]
value = 31.658983701650
exact = "32 − 3(1 − π/4) − (1 − 3π/4 + √2) + F, with F = 0.360808283638 the volume the ball fills between the three convex rounds past the flat ends of the straight concave rounds (a surface integral, one term by quadrature)"

[area]
value = 68.252314678287
exact = "54 + 6π − 6√2 + (3 acos(1/3) − π) + 3S, with S = 1.112251511 the area of one strip swept by the ball between two convex rounds (by quadrature)"
+++

Three square bars from a shared cube: the cube from (0, 0, 0) to (2, 2, 2), and a bar 2 long and
2 square along each axis, from x = 2 to x = 4, from y = 2 to y = 4 and from z = 2 to z = 4. Six
edges meet at the vertex (2, 2, 2). The three that run out along the bars are convex, the three
that run back to (0, 2, 2), (2, 0, 2) and (2, 2, 0) are concave, and they alternate round the
vertex. Round all six to radius 1.

No ball of radius 1 touches all six faces at that vertex, so the answer depends on which edges are
rolled first. This is Blake Courter's "teddy bear" round test (GrabCAD, Teddy Bear Collection,
2012), which published kernels answer differently.

**Convex edges first.** Each convex round is a quarter of a cylinder of radius 1 about an axis
through (1, 1, 1). Run on past the vertex, the three cut each other in arcs of ellipses that meet
at (1 + 1/√2)(1, 1, 1), and take from the cube [1, 2]³ what lies outside all three cylinders, of
volume 1 − 3π/4 + √2. Each concave edge is then 1 long. Its round is a quarter of a cylinder of
radius 1, added, about the line x = 3, y = 3 (and likewise for the other two), from the outer face
to the plane where a crease between two convex rounds begins. From there the ball rolls on between
those two rounds, its centre 2 from both their axes, until at K = (1 + √2)(1, 1, 1) it touches all
three; the three strips it sweeps and the triangle of the sphere about K between them, whose sides
are sixths of great circles, close the corner. The middle of the corner is a hollow part of a
sphere.

**As a set:** with U the union of the three quarter-spaces {y ≤ 2, z ≤ 2}, {x ≤ 2, z ≤ 2} and
{x ≤ 2, y ≤ 2}, and B the unit ball,

$$\bigl((U \ominus B) \oplus B \oplus B\bigr) \ominus B \;\cap\; [0, 4]^3$$

the opening of U by the ball, then closed by it: every point not reached by a ball that stays
outside the opened solid.
