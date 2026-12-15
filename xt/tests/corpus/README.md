# XT corpus

`sphere.x_t` is an original hand-authored schema 12006 test case (Apache-2.0).
It represents a single ball centered at (1, −2, 3) with radius 2.5, polar axis
+Z and meridian +X. The index set skips 4, the surface precedes its face and
the two regions share the face through different shells. No external CAD
system has verified this fixture. See [sources](../../../SOURCES.md).

`cylinder.x_t` is a hand-authored radius 2, height 5 solid along +Z. Both
cap planes have natural normal +Z, so the bottom face reverses that normal.
The wall has two separate one-fin loops. Both edges are vertex-free circles.

`block.x_t` is an original constructed box spanning (0,0,0) to (2,3,4).
Its six outward quadrilaterals were enumerated from the corner coordinates
independently of the Rust codec. Each straight line goes from the lower to
the higher vertex index. Three fins end at each vertex.

`frustum.x_t` tapers from radius 6 to 2.25 over height 5. Its XT axis
points down, away from the apex, as Onshape writes it. Both signs are
positive, and the core holds the cone as the file gives it. `torus.x_t` has major and minor radii 5 and 2.5. Both are
original analytic cases derived from the public reference.

`trimmed-wire.x_t` has a two-unit segment of a line. The first vertex
misses the line by 1e-6, within its explicit 1e-5 tolerance. The wire's
two dummy fins store its vertices. Its basis line has a one-element
geometric-owner ring. This is an original record-layer fixture.

The hand-authored variant `tolerant-block.x_t` replaces edge 24 of the block
with two fin-owned trimmed SP-curves. The polynomial and rational UV
curves have different parameter speeds but follow the same line in space.

`boss-root.x_t` and `rolled-rim.x_t` start from this project's own
`openkernel_corpus::turned::{filleted_boss, rounded_rim}` exports.
Each analytic torus was replaced by a rolling-ball surface (56), its
circular spine and three geometric-owner rings (141). The first is a
concave transition and the second rounds a convex rim.

`rolled-block.x_t` was built from our `rounded::rounded_box` export.
The twelve quarter cylinders were replaced with straight rolling-ball
definitions, one per edge. Each plane is referenced by four rolls.
The eight spherical corner patches are unchanged.

`oblique-sweep.x_t` is a synthetic radius-two circle translated by
(3,0,4) to make a slanted solid. Its sweep direction points back from
the upper circle and v spans −5 to 0. The volume is 16π and the
centre is (1.5,0,2). The face uses the reversed surface sense.
