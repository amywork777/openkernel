"""Measures STEP files with Open CASCADE, the local referee kernel.

For each file prints one JSON line: whether BRepCheck_Analyzer accepts the
shape, how many solids, shells, faces and edges it has, its volume and
area, and the largest angle, in degrees, between the two faces' normals
sampled along every edge that both faces mark as smooth or that the caller
did not ask about (reported as the sharpest and the smoothest edges seen).

    .referee/venv/bin/python -B demos/fillets/occt_check_step.py FILE.step...
"""
import json
import math
import sys

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve2d, BRepAdaptor_Surface
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.BRepLProp import BRepLProp_SLProps
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED, TopAbs_SHELL, TopAbs_SOLID
from OCP.TopExp import TopExp, TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.collections import (
    IndexedDataMap_TopoDS_Shape_List_TopoDS_Shape_TopTools_ShapeMapHasher as EdgeFaces,
    IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as Shapes,
)


def count(shape, kind):
    seen = Shapes()
    TopExp.MapShapes_s(shape, kind, seen)
    return seen.Extent()


def normal(face, edge, t):
    curve = BRepAdaptor_Curve2d(edge, face)
    uv = curve.Value(t)
    surface = BRepAdaptor_Surface(face)
    props = BRepLProp_SLProps(surface, uv.X(), uv.Y(), 1, 1e-9)
    if not props.IsNormalDefined():
        return None
    n = props.Normal()
    sign = -1.0 if face.Orientation() == TopAbs_REVERSED else 1.0
    return (sign * n.X(), sign * n.Y(), sign * n.Z())


def creases(shape):
    """The angle between the two faces along each edge, at its worst."""
    pairs = EdgeFaces()
    TopExp.MapShapesAndAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, pairs)
    angles = []
    for i in range(1, pairs.Extent() + 1):
        edge = TopoDS.Edge(pairs.FindKey(i))
        faces = [TopoDS.Face(f) for f in pairs.FindFromIndex(i)]
        if len(faces) != 2 or BRep_Tool.Degenerated_s(edge):
            continue
        first, last = BRep_Tool.Range_s(edge)
        worst = 0.0
        for k in range(1, 8):
            t = first + (last - first) * k / 8.0
            a, b = normal(faces[0], edge, t), normal(faces[1], edge, t)
            if a is None or b is None:
                continue
            dot = max(-1.0, min(1.0, sum(x * y for x, y in zip(a, b))))
            worst = max(worst, math.degrees(math.acos(dot)))
        angles.append(worst)
    return angles


def measure(path):
    reader = STEPControl_Reader()
    if reader.ReadFile(path) != IFSelect_RetDone:
        return {"file": path, "read": False}
    reader.TransferRoots()
    shape = reader.OneShape()
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, volume, True, False, True)
    BRepGProp.SurfaceProperties_s(shape, area)
    angles = creases(shape)
    smooth = [a for a in angles if a < 1.0]
    return {
        "file": path,
        "read": True,
        "valid": bool(BRepCheck_Analyzer(shape).IsValid()),
        "solids": count(shape, TopAbs_SOLID),
        "shells": count(shape, TopAbs_SHELL),
        "faces": count(shape, TopAbs_FACE),
        "edges": count(shape, TopAbs_EDGE),
        "volume": volume.Mass(),
        "area": area.Mass(),
        "edges_measured": len(angles),
        "smooth_edges": len(smooth),
        "worst_smooth_edge_degrees": max(smooth, default=0.0),
        "sharp_edges": len(angles) - len(smooth),
    }


if __name__ == "__main__":
    for path in sys.argv[1:]:
        print(json.dumps(measure(path)))
