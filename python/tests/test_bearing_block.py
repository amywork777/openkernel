"""The bearing block of issue #1: a plate, a pedestal and a boss across it, with
edge rounds that run through the blends between them, one by one, in chains and
cut by hand, against volumes known in closed form."""
import math

import pytest
from openkernel import *

near = lambda a, b: abs(a - b) < 1e-6
# What a round and a chamfer of size 1 take of a square corner, and its first
# moment about the corner: along a bend this is taken nearer or further out.
SECTION = {fillet: (1 - math.pi / 4, (5 / 3 - math.pi / 2) / 2), chamfer: (1 / 2, 1 / 6)}
NECK = math.acos(38 / 46)
SHOULDER = 52 - math.sqrt(46**2 - 38**2)
BOSS = 52 - math.sqrt(36**2 - 28**2)


def housing(plan_corners=False, blend=True):
    base = extrude(Rectangle(150, 46), amount=16)
    if plan_corners:
        base = fillet(base.edges().filter_by(Axis.Z), 8)
    body = base + Box(56, 46, 36).moved((-28, -23, 16)) + Cylinder(36, 46).rotate(Axis.X, -90).moved((0, -23, 52))
    body = fillet([e for e in body.edges().filter_by(GeomType.LINE)
                   if near(e.center[2], 16) and near(abs(e.center[0]), 28)], 5)
    if blend:
        body = fillet([e for e in body.edges().filter_by(GeomType.LINE)
                       if near(abs(e.center[0]), 28) and e.center[2] > 21.1 and near(abs(e.direction[1]), 1)], 10)
    return body


@pytest.fixture(scope="module")
def blocks():
    return {blend: housing(blend=blend) for blend in (False, True)}


def sound(shape):
    assert shape.problems() == [] and shape.is_valid()
    for form in ("step", "xt"):
        assert shape._solid.text(form)
    return shape


def takes(body, made, volume):
    assert body.volume - sound(made).volume == pytest.approx(volume, rel=1e-6)


def right_side(body):
    """The outline of the front, from the plate's top to the boss's rim."""
    return sorted((e for e in body.edges()
                   if near(e.center[1], -23) and e.center[0] > 27.9 and 15.9 < e.center[2] < 40),
                  key=lambda e: e.center[2])


def under_the_boss(feature):
    """What stopping on the boss itself leaves to take of the wall above the foot."""
    deep = (lambda x: 1 - math.sqrt(x * (2 - x))) if feature is fillet else (lambda x: 1 - x)
    n = 20000
    total = 0.0
    for i in range(n):
        # Even steps of an angle, for the end where the round is steep.
        a = (i + .5) * math.pi / 2 / n
        x = 1 - math.cos(a)
        total += deep(x) * (52 - math.sqrt(36**2 - (28 - x)**2) - 21) * math.sin(a)
    return total * math.pi / 2 / n


def pieces(feature, blend):
    area, moment = SECTION[feature]
    found = [42 * area, math.pi / 2 * (5 * area + moment)]
    if blend:
        return found + [(SHOULDER - 21) * area, NECK * (10 * area + moment)]
    return found + [under_the_boss(feature)]


@pytest.mark.parametrize("radius", (.5, 1., 1.5, 2., 2.4, 3.))
def test_thin_rounds_of_a_plate_with_round_corners(radius):
    plate = fillet(Box(150, 46, 16).edges().filter_by(Axis.Z), 8)
    rim = [e for e in plate.edges() if near(e.center[2], 16)]
    area, moment = SECTION[fillet]
    straight = 2 * (150 - 16) + 2 * (46 - 16)
    takes(plate, fillet(rim, radius),
          straight * area * radius**2 + 2 * math.pi * (8 * area * radius**2 - moment * radius**3))


@pytest.mark.parametrize("feature", (fillet, chamfer))
@pytest.mark.parametrize("blend", (False, True))
def test_the_outline_as_a_chain_and_edge_by_edge(blocks, blend, feature):
    body = blocks[blend]
    chain, want = right_side(body), pieces(feature, blend)
    assert [e.kind.value for e in chain] == ["LINE", "CIRCLE", "LINE", "CIRCLE"][:len(want)]
    takes(body, feature(chain, 1), sum(want))
    for edge, volume in zip(chain, want):
        takes(body, feature([edge], 1), volume)


@pytest.mark.parametrize("feature", (fillet, chamfer))
def test_the_whole_outline_and_the_rims_of_the_boss(blocks, feature):
    body = blocks[True]
    area, moment = SECTION[feature]
    rim = (math.pi + 2 * NECK) * (36 * area - moment)
    outline = [e for e in body.edges() if near(e.center[1], -23) and e.center[2] > 16.5]
    assert len(outline) == 7
    takes(body, feature(outline, 1), 2 * sum(pieces(feature, True)[1:]) + rim)
    rims = [e for e in body.edges().filter_by(GeomType.CIRCLE)
            if near(e.center[2], 52) and near(abs(e.center[1]), 23)]
    assert [e.radius for e in rims] == [36, 36]
    takes(body, feature([e for e in rims if e.center[1] < 0], 1), rim)
    takes(body, feature(rims, 1), 2 * rim)


def shared_by_rod_and_ring(gap):
    """What a rod of radius 36 has in common with a ring whose hole comes within
    `gap` of it: at each height one lens less another."""
    distance = 46 + gap

    def lens(q):
        part = lambda a, b: math.acos(max(-1, min(1, (distance**2 + a * a - b * b) / (2 * distance * a))))
        return sum(a * a * (t - math.sin(t) * math.cos(t)) for a, t in ((36, part(36, q)), (q, part(q, 36))))

    n, total = 20000, 0.0
    for i in range(n):
        s = (i + .5) / n
        u = math.pi / 2 * s * s
        total += (lens(12.5 + 2.5 * math.cos(u)) - lens(12.5 - 2.5 * math.cos(u))) * 2.5 * math.cos(u) * math.pi * s
    return 2 * total / n


@pytest.mark.parametrize("gap", (0., 1e-6, -1e-6, 1e-3, -1e-3))
def test_a_ring_beside_a_rod(gap):
    rod, ring = Cylinder(36, 46), Torus(12.5, 2.5).moved((46 + gap, 0, 23))
    cut = rod - ring
    assert rod.volume - cut.volume == pytest.approx(shared_by_rod_and_ring(gap), rel=1e-6)
    for form in ("step", "xt"):
        assert cut._solid.text(form)
    # Where the two just touch the groove closes to a point, and the solid
    # has nothing there: it says so, and can be written all the same.
    if gap:
        assert cut.is_valid()
    else:
        assert not cut.is_valid()
        [reason] = cut.problems()
        assert reason.startswith("VertexNotManifold")


DEPTH = 2.5


def sector(cut, angles, reach):
    points = [(0, 0)] + [(reach * math.cos(math.radians(a)), reach * math.sin(math.radians(a))) for a in angles]
    return cut & extrude(Polygon(*points, plane=Plane.XY.offset(-DEPTH - 2)), amount=DEPTH + 4)


def arc_cutter():
    """The round of the foot, as a body to cut away."""
    cut = Cylinder(5 + DEPTH, DEPTH + 1).moved((0, 0, -DEPTH)) - Cylinder(4, DEPTH + 3).moved((0, 0, -DEPTH - 1))
    cut = cut - Torus(5 + DEPTH, DEPTH).moved((0, 0, -DEPTH))
    return sector(cut, (180, 270), 3 * (5 + DEPTH)).rotate(Axis.X, 90).moved((33, -23, 21))


def rim_cutter(*angles):
    cut = Cylinder(37, DEPTH + 1).moved((0, 0, -DEPTH)) - Cylinder(36 - DEPTH, DEPTH + 3).moved((0, 0, -DEPTH - 1))
    cut = cut - Torus(36 - DEPTH, DEPTH).moved((0, 0, -DEPTH))
    return sector(cut, angles, 120).rotate(Axis.X, 90).moved((0, -23, 52))


@pytest.mark.parametrize("angles", ((-34, 49), (49, 131)))
def test_part_of_a_rim_cut_by_hand(blocks, angles):
    area, moment = (size * DEPTH**n for size, n in zip(SECTION[fillet], (2, 3)))
    volume = math.radians(angles[1] - angles[0]) * (36 * area - moment)
    lone = Cylinder(36, 46).rotate(Axis.X, -90).moved((0, -23, 52))
    for body in (lone, blocks[True]):
        takes(body, body - rim_cutter(*angles), volume)


def test_rounds_cut_by_hand_in_either_order(blocks):
    area, moment = (size * DEPTH**n for size, n in zip(SECTION[fillet], (2, 3)))
    bend, straight = math.pi / 2 * (5 * area + moment), 34 * area
    arc = arc_cutter()
    bar = (Box(34, DEPTH + 1, DEPTH + 1).moved((33, -24, 16 - DEPTH))
           - Cylinder(DEPTH, 38).rotate(Axis.Y, 90).moved((31, -23 + DEPTH, 16 - DEPTH)))
    body = blocks[True]
    takes(body, body - arc, bend)
    takes(body, body - bar, straight)
    takes(body, body - arc - bar, bend + straight)
    takes(body, body - bar - arc, bend + straight)
    cornered = housing(plan_corners=True)
    takes(cornered, cornered - arc, bend)


def test_radii_tell_concentric_edges_apart():
    washer = Cylinder(5, 2) - Cylinder(3, 2)
    top = [e for e in washer.edges() if near(e.center[2], 2)]
    assert [e.center for e in top] == [top[0].center] * 2
    assert sorted(e.radius for e in top) == [3, 5]
    [bore] = washer.faces().filter_by(lambda f: f.radius == 3)
    assert bore.kind == GeomType.CYLINDER and bore.radii == (3,)
    assert all(f.radius is None and f.radii == () for f in washer.faces().filter_by(GeomType.PLANE))
    [ball] = Sphere(4).faces()
    [ring] = Torus(6, 2).faces()
    assert ball.radius == 4 and ring.radius is None and ring.radii == (6, 2)
    assert {e.radius for e in Box(1, 2, 3).edges()} == {None}


def test_what_is_valid_asks_for():
    box = Box(1, 1, 1)
    assert box.problems() == []
    apart = box + box.moved((3, 0, 0))
    assert not apart.is_valid() and apart.problems() == ["the body has 2 separate solids, not one"]
    # Two blocks that meet along an edge, and at a corner.
    for offset, code in (((1, 1, 0), "EdgeNotManifold"), ((1, 1, 1), "VertexNotManifold")):
        touching = box + box.moved(offset)
        assert not touching.is_valid()
        assert any(reason.startswith(code) for reason in touching.problems())
