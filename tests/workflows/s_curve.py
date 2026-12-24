"""The S-curve plate workflow in Open CASCADE, and what its solids should be."""
import math
from pathlib import Path

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet, BRepFilletAPI_MakeFillet2d
from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
from OCP.Geom import Geom_BSplineCurve
from OCP.TopAbs import TopAbs_EDGE, TopAbs_VERTEX
from OCP.TopoDS import TopoDS
from OCP.collections import Array1_double, Array1_gp_Pnt, Array1_int
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt, gp_Vec

from measure import listed

FILE = Path(__file__).resolve().parent / "s_curve_cases.txt"


def read(text):
    cases, case, sides = {}, None, None
    for line in text.splitlines():
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        key, rest = words[0], words[1:]
        if key == "case":
            case = {"id": rest[0], "exact": None}
        elif key == "route":
            case["route"] = rest[0]
        elif key == "round":
            case["R"], case["corners"] = float(rest[0]), [int(w) for w in rest[1:]]
        elif key == "height":
            case["h"] = float(rest[0])
        elif key == "rim":
            case["rim"], case["r"], case["chain"] = rest[0], float(rest[1]), [int(w) for w in rest[2:]]
        elif key == "exact":
            case["exact"] = (float(rest[0]), float(rest[1]), int(rest[2]))
        elif key in ("outline", "rounded"):
            sides = case[key] = []
        elif key == "end":
            cases[case["id"]] = case
        elif key == "line":
            sides.append(("line", tuple(map(float, rest))))
        elif key == "spline":
            p, n = int(rest[0]), int(rest[1])
            v = list(map(float, rest[2:]))
            sides.append(("spline", p, v[: n + p + 1], list(zip(v[n + p + 1 :: 2], v[n + p + 2 :: 2]))))
    return cases


def load():
    return read(FILE.read_text())


def end(side):
    return side[1] if side[0] == "line" else side[3][-1]


def corner(outline, i):
    return end(outline[i - 1])


def pnt(p, z=0.0):
    return gp_Pnt(p[0], p[1], z)


def edge_of(a, side):
    if side[0] == "line":
        return BRepBuilderAPI_MakeEdge(pnt(a), pnt(side[1])).Edge()
    _, p, knots, points = side
    distinct = sorted(set(knots))
    poles = Array1_gp_Pnt(1, len(points))
    for i, q in enumerate(points):
        poles.SetValue(i + 1, pnt(q))
    ts, ms = Array1_double(1, len(distinct)), Array1_int(1, len(distinct))
    for i, t in enumerate(distinct):
        ts.SetValue(i + 1, t)
        ms.SetValue(i + 1, knots.count(t))
    return BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(poles, ts, ms, p, False)).Edge()


def sample(edge, n=33):
    curve = BRepAdaptor_Curve(edge)
    a, b = curve.FirstParameter(), curve.LastParameter()
    points = [curve.Value(a + (b - a) * k / (n - 1)) for k in range(n)]
    return [(p.X(), p.Y(), p.Z()) for p in points]


def flat_at(solid, z):
    return [e for e in listed(solid, TopAbs_EDGE) if all(abs(p[2] - z) < 1e-7 for p in sample(TopoDS.Edge(e)))]


def middle(a, side):
    """A point half way along a side, as the OpenKernel probe picks it."""
    if side[0] == "line":
        return ((a[0] + side[1][0]) / 2, (a[1] + side[1][1]) / 2)
    curve = BRepAdaptor_Curve(edge_of(a, side))
    p = curve.Value(0.5 * (curve.FirstParameter() + curve.LastParameter()))
    return (p.X(), p.Y())


def nearest(edges, p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    v = BRepBuilderAPI_MakeVertex(gp_Pnt(*p)).Vertex()
    near = [e for e in edges if BRepExtrema_DistShapeShape(v, e).Value() < 1e-3]
    if len(near) != 1:
        raise RuntimeError(f"{len(near)} edges at a picked point")
    return near[0]


def fillet(solid, edges, radius):
    maker = BRepFilletAPI_MakeFillet(solid)
    for e in edges:
        e = TopoDS.Edge(e)
        if maker.Contour(e) == 0:  # not yet reached along a tangent run
            maker.Add(radius, e)
    maker.Build()
    if not maker.IsDone():
        raise RuntimeError("BRepFilletAPI_MakeFillet is not done")
    return maker.Shape()


def build(case):
    outline = case["outline"]
    wire = BRepBuilderAPI_MakeWire()
    for i, side in enumerate(outline):
        wire.Add(edge_of(corner(outline, i), side))
    face = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), wire.Wire()).Face()
    if case["route"] == "sketch" and case["R"]:
        rounds = BRepFilletAPI_MakeFillet2d(face)
        for i in case["corners"]:
            c = corner(outline, i)
            at = [TopoDS.Vertex(v) for v in listed(face, TopAbs_VERTEX)
                  if BRep_Tool.Pnt_s(TopoDS.Vertex(v)).Distance(pnt(c)) < 1e-7]
            rounds.AddFillet(at[0], case["R"])
            if "ChFi2d_IsDone" not in str(rounds.Status()):
                raise RuntimeError(f"BRepFilletAPI_MakeFillet2d: {str(rounds.Status()).split('.')[-1]}")
        rounds.Build()
        face = rounds.Shape()
    h = case["h"]
    solid = BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, h)).Shape()
    if case["route"] == "solid":
        every = listed(solid, TopAbs_EDGE)
        solid = fillet(solid, [nearest(every, (*corner(outline, i), h / 2)) for i in case["corners"]], case["R"])
    if case["rim"] == "none":
        return solid
    if case["rim"] == "chain":
        top = flat_at(solid, h)
        edges = [nearest(top, (*middle(corner(outline, i), outline[i]), h)) for i in case["chain"]]
    else:
        edges = flat_at(solid, h) + (flat_at(solid, 0.0) if case["rim"] == "both" else [])
    return fillet(solid, edges, case["r"])


def may_be_sharp(case):
    """Where the finished plate is meant to have corners: rims not rounded,
    uprights not rounded, and where a run of rounds stops at a wall."""
    h, r, rim = case["h"], case["r"], case["rim"]
    corners = [] if case["R"] else [corner(case["outline"], i) for i in case["corners"]]
    walls = [corner(case["outline"], i)[0] for i in case["corners"]]

    def test(points):
        if rim != "both" and all(abs(p[2]) < 1e-5 for p in points):
            return True
        if rim in ("none", "chain") and all(abs(p[2] - h) < 1e-5 for p in points):
            # Where a chain was rounded its own contact line is smooth; the
            # sharp ones left are along the other sides, below the chain.
            return rim == "none" or not on_chain(points)
        if any(all(math.dist(p[:2], c) < 2.5 * r + 1e-5 for p in points) for c in corners):
            return True  # an upright, or the mitre two rounds make over it
        return rim == "chain" and any(all(abs(p[0] - x) < 1e-5 for p in points) for x in (min(walls), max(walls)))

    def on_chain(points):
        # Contact lines of the chain are at the round's radius from the S side.
        outline = case["outline"]
        spline = outline[case["chain"][1]]
        curve = [middle_point for middle_point in _dense(case, spline)]
        lines = [corner(outline, case["chain"][0]), end(outline[case["chain"][0]]),
                 corner(outline, case["chain"][2]), end(outline[case["chain"][2]])]
        curve += [tuple(a + (b - a) * k / 40 for a, b in zip(p, q))
                  for p, q in (lines[:2], lines[2:]) for k in range(41)]
        return all(abs(min(math.dist(p[:2], q) for q in curve) - r) < 0.02 + 0.02 * r for p in points)

    return test


def _dense(case, spline):
    if "_dense" not in case:
        case["_dense"] = [p[:2] for p in sample(edge_of(None, spline), 1200)]
    return case["_dense"]
