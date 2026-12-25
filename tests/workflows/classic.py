"""The classic workflows in Open CASCADE. The steps are explained at the top
of classic_cases.txt, and every step is OCCT's own function for it."""
import math
from pathlib import Path

from OCP.BRep import BRep_Tool
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Transform
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer, BRepFilletAPI_MakeFillet
from OCP.BRepLib import BRepLib
from OCP.BRepOffset import BRepOffset_MakeOffset, BRepOffset_Skin
from OCP.BRepOffsetAPI import BRepOffsetAPI_DraftAngle, BRepOffsetAPI_MakePipeShell, BRepOffsetAPI_MakeThickSolid
from OCP.BRepPrimAPI import (
    BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakePrism, BRepPrimAPI_MakeRevol,
    BRepPrimAPI_MakeSphere,
)
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import Geom_CylindricalSurface
from OCP.Geom2d import Geom2d_Line
from OCP.GeomAbs import GeomAbs_Arc, GeomAbs_Intersection
from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SOLID
from OCP.TopExp import TopExp
from OCP.TopoDS import TopoDS
from OCP.collections import Array1_gp_Pnt2d, List_TopoDS_Shape
from OCP.gp import gp_Ax1, gp_Ax2, gp_Ax3, gp_Circ, gp_Dir, gp_Dir2d, gp_Pln, gp_Pnt, gp_Pnt2d, gp_Trsf, gp_Vec

from measure import listed

FILE = Path(__file__).resolve().parent / "classic_cases.txt"


def load():
    cases, case = {}, None
    for line in FILE.read_text().splitlines():
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] == "case":
            case = {"id": words[1], "steps": [], "exact": []}
        elif words[0] == "end":
            cases[case["id"]] = case
        elif words[0] == "exact":
            case["exact"].append((float(words[1]), float(words[2]), int(words[3])))
        else:
            case["steps"].append(words)
    return cases


def may_be_sharp(case):
    """These parts have no crease between a tenth of a degree and eight: one
    that turns by so little was meant to be smooth."""
    def test(points):
        return False

    test.ceiling = 8.0
    return test


def nearest(shape, kind, p):
    v = BRepBuilderAPI_MakeVertex(gp_Pnt(*p)).Vertex()
    near = [s for s in listed(shape, kind) if BRepExtrema_DistShapeShape(v, s).Value() < 1e-3]
    if kind == TopAbs_EDGE:
        near = [s for s in near if not BRep_Tool.Degenerated_s(TopoDS.Edge(s))]
    if len(near) != 1:
        raise RuntimeError(f"{len(near)} {'edges' if kind == TopAbs_EDGE else 'faces'} at a picked point")
    return TopoDS.Edge(near[0]) if kind == TopAbs_EDGE else TopoDS.Face(near[0])


def face_of(words, place):
    sides, at = [], 0
    while at < len(words):
        if words[at] == "L":
            sides.append(("L", *map(float, words[at + 1 : at + 3])))
            at += 3
        else:
            sides.append(("A", *map(float, words[at + 1 : at + 5]), words[at + 5]))
            at += 6
    wire, before = BRepBuilderAPI_MakeWire(), sides[-1][1:3]
    for side in sides:
        to = side[1:3]
        if side[0] == "L":
            edge = BRepBuilderAPI_MakeEdge(place(*before), place(*to)).Edge()
        else:
            cx, cy, way = side[3:]
            r = math.dist(to, (cx, cy))
            a = math.atan2(before[1] - cy, before[0] - cx)
            sweep = (math.atan2(to[1] - cy, to[0] - cx) - a) % (2 * math.pi)
            if way == "right":
                sweep -= 2 * math.pi
            mid = (cx + r * math.cos(a + sweep / 2), cy + r * math.sin(a + sweep / 2))
            edge = BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(place(*before), place(*mid), place(*to)).Value()).Edge()
        wire.Add(edge)
        before = to
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def done(maker, name):
    if not maker.IsDone():
        raise RuntimeError(f"{name} is not done")
    return maker.Shape()


def one(shape):
    """The solid in a compound of one."""
    solids = listed(shape, TopAbs_SOLID)
    return solids[0] if len(solids) == 1 else shape


def build(case):
    stack = []
    for word, *rest in case["steps"]:
        if word in ("prism", "spin"):
            if word == "prism":
                z, h = map(float, rest[:2])
                face = face_of(rest[2:], lambda x, y: gp_Pnt(x, y, z))
                stack.append(done(BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, h)), "BRepPrimAPI_MakePrism"))
            else:
                face = face_of(rest[1:], lambda x, z: gp_Pnt(x, 0, z))
                about, turn = gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), float(rest[0])
                maker = (BRepPrimAPI_MakeRevol(face, about) if turn == 360
                         else BRepPrimAPI_MakeRevol(face, about, math.radians(turn)))
                stack.append(done(maker, "BRepPrimAPI_MakeRevol"))
            continue
        n = [float(w) for w in rest]
        picks = lambda k: [tuple(n[i : i + 3]) for i in range(k, len(n), 3)]
        if word == "box":
            stack.append(BRepPrimAPI_MakeBox(gp_Pnt(*n[:3]), gp_Pnt(*n[3:])).Shape())
        elif word == "cylinder":
            stack.append(BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(*n[:3]), gp_Dir(*n[3:6])), n[6], n[7]).Shape())
        elif word == "ball":
            stack.append(BRepPrimAPI_MakeSphere(gp_Pnt(*n[:3]), n[3]).Shape())
        elif word == "move":
            way = gp_Trsf()
            way.SetTranslation(gp_Vec(*n))
            stack.append(BRepBuilderAPI_Transform(stack.pop(), way, True).Shape())
        elif word == "coil":
            stack.append(coil(*n))
        elif word in ("add", "cut", "common"):
            b, a = stack.pop(), stack.pop()
            kind = {"add": BRepAlgoAPI_Fuse, "cut": BRepAlgoAPI_Cut, "common": BRepAlgoAPI_Common}[word]
            joined = ShapeUpgrade_UnifySameDomain(done(kind(a, b), kind.__name__), True, True, False)
            joined.Build()
            stack.append(one(joined.Shape()))
        else:
            stack.append(one(change(stack.pop(), word, n, picks)))
    return stack.pop()


def coil(radius, pitch, rho, z, turns):
    wall = Geom_CylindricalSurface(gp_Ax3(gp_Pnt(0, 0, z), gp_Dir(0, 0, 1)), radius)
    slope = math.hypot(2 * math.pi, pitch)
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(2 * math.pi, pitch))
    helix = BRepBuilderAPI_MakeEdge(line, wall, 0.0, turns * slope).Edge()
    BRepLib.BuildCurves3d_s(helix)
    along = gp_Dir(0, 2 * math.pi * radius, pitch)
    disc = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(gp_Pnt(radius, 0, z), along), rho)).Edge()
    maker = BRepOffsetAPI_MakePipeShell(BRepBuilderAPI_MakeWire(helix).Wire())
    maker.SetMode(True)  # Frenet: on a helix, the screw motion itself
    maker.SetTolerance(1e-7, 1e-7, 1e-3)
    maker.Add(BRepBuilderAPI_MakeWire(disc).Wire())
    maker.Build()
    if not maker.IsDone() or not maker.MakeSolid():
        raise RuntimeError("BRepOffsetAPI_MakePipeShell is not done")
    solid = TopoDS.Solid(maker.Shape())
    BRepLib.OrientClosedSolid_s(solid)  # it may come out inside out
    return solid


def change(shape, word, n, picks):
    if word in ("fillet", "chamfer"):
        maker = (BRepFilletAPI_MakeFillet if word == "fillet" else BRepFilletAPI_MakeChamfer)(shape)
        for p in picks(1):
            edge = nearest(shape, TopAbs_EDGE, p)
            if maker.Contour(edge) == 0:
                maker.Add(n[0], edge)
        maker.Build()
        return done(maker, f"BRepFilletAPI_Make{word.capitalize()}")
    if word == "vary":
        edge = nearest(shape, TopAbs_EDGE, n[5:8])
        first = BRep_Tool.Pnt_s(TopExp.FirstVertex_s(edge, True))
        r0, r1 = (n[0], n[1]) if first.Distance(gp_Pnt(*n[2:5])) < 1e-6 else (n[1], n[0])
        # Add(r0, r1, edge) eases the radius in and out. The part asks for one
        # that grows evenly, which takes a table, and a fine one.
        table = Array1_gp_Pnt2d(1, 33)
        for k in range(33):
            table.SetValue(k + 1, gp_Pnt2d(k / 32, r0 + (r1 - r0) * k / 32))
        maker = BRepFilletAPI_MakeFillet(shape)
        maker.Add(table, edge)
        maker.Build()
        return done(maker, "BRepFilletAPI_MakeFillet")
    if word == "shell":
        opened = List_TopoDS_Shape()
        for p in picks(1):
            opened.Append(nearest(shape, TopAbs_FACE, p))
        maker = BRepOffsetAPI_MakeThickSolid()
        maker.MakeThickSolidByJoin(shape, opened, -n[0], 1e-6, BRepOffset_Skin, False, False, GeomAbs_Arc)
        return done(maker, "BRepOffsetAPI_MakeThickSolid")
    if word == "offset":
        maker = BRepOffset_MakeOffset(shape, 0.0, 1e-6, BRepOffset_Skin, False, False, GeomAbs_Intersection)
        maker.SetOffsetOnFace(nearest(shape, TopAbs_FACE, n[1:4]), n[0])
        maker.MakeOffsetShape()
        return done(maker, "BRepOffset_MakeOffset")
    if word == "draft":
        maker, plane = BRepOffsetAPI_DraftAngle(shape), gp_Pln(gp_Pnt(0, 0, n[1]), gp_Dir(0, 0, 1))
        for p in picks(2):
            maker.Add(nearest(shape, TopAbs_FACE, p), gp_Dir(0, 0, 1), math.radians(n[0]), plane)
            if not maker.AddDone():
                raise RuntimeError("BRepOffsetAPI_DraftAngle takes no such face")
        maker.Build()
        return done(maker, "BRepOffsetAPI_DraftAngle")
    raise RuntimeError(f"no step called {word}")
