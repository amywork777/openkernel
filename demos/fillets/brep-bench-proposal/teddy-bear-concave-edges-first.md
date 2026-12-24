+++
title = "A teddy bear's middle rounded, concave edges first"
tags = ["fillet", "corner", "mixed", "concave", "sphere", "order"]
origin = "Blake Courter, GrabCAD Teddy Bear Collection (2012); the 'male' case"

[volume]
value = 32.341016298350
exact = "64 − V, V = 31.658983701650 the volume with the convex edges rounded first: the block [0, 4]³ less this solid is that one turned through the vertex"

[area]
value = 68.252314678287
exact = "the same as with the convex edges first: the two solids' rounded faces are congruent and their flat faces are equal in area"
+++

Three square bars from a shared cube: the cube from (0, 0, 0) to (2, 2, 2), and a bar 2 long and
2 square along each axis, from x = 2 to x = 4, from y = 2 to y = 4 and from z = 2 to z = 4. Six
edges meet at the vertex (2, 2, 2). The three that run out along the bars are convex, the three
that run back to (0, 2, 2), (2, 0, 2) and (2, 2, 0) are concave, and they alternate round the
vertex. Round all six to radius 1.

No ball of radius 1 touches all six faces at that vertex, so the answer depends on which edges are
rolled first. This is Blake Courter's "teddy bear" round test (GrabCAD, Teddy Bear Collection,
2012), which published kernels answer differently.

**Concave edges first.** Each concave round is a quarter of a cylinder of radius 1, added, about
an axis through (3, 3, 3). Run on past the vertex, the three meet in arcs of ellipses at
(3 − 1/√2)(1, 1, 1) and add to the cube [2, 3]³ what lies outside all three cylinders. Each convex
edge is then rounded from its bar's end to the plane where a crease between two concave rounds
begins, 1 short of the vertex, and the ball rolls on inside the material between those two rounds
until at K = (3 − √2)(1, 1, 1) it touches all three. The middle of the corner is a raised part of
a sphere about K.

The block [0, 4]³ less this solid is the solid with the convex edges rounded first, reflected
through (2, 2, 2).

**As a set:** with U and B as for the convex-first case,

$$\bigl((U \oplus B) \ominus B \ominus B\bigr) \oplus B \;\cap\; [0, 4]^3$$

the closing of U by the ball, then opened by it.
