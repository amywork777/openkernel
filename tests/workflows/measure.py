"""The referee for the workflow suites: Open CASCADE reads each STEP file and
says what is in it. Neither kernel's own word is used for a grade.

Validity is BRepCheck's. Volume and area are integrated by the repository's
own OCCT referee, onshape-referee/occt_mass.py, unchanged. OCCT's ordinary
BRepGProp misreads faces bounded by splines: it is off by 4e-4 on a plain
extrusion of the wavy S-curve whichever kernel made it. occt_mass cuts its
integrals at a B-spline surface's knots but not at those of a curve that OCCT
stores as swept (its own way of keeping an extruded spline), so every swept
surface is first rewritten, exactly, as the B-spline surface it is. Both
kernels' files are read the same way. The ordinary reading is kept as
`stock_volume` and `stock_area`. Set WORKFLOW_SECOND_MASS to brep-bench's
`mass` program to have its reading of each file recorded beside these.
The angle between the two faces along every
edge is sampled at seven places. The grade is the bench's: the file holds one
valid closed solid, and its volume and area are within 1e-6 (relative) of the
exact ones. An edge that should be smooth must also not turn by over 0.1
degrees.
"""
import json
import math
import os
import subprocess
import sys
from pathlib import Path

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Curve2d, BRepAdaptor_Surface
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.BRepLProp import BRepLProp_SLProps
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.ShapeCustom import ShapeCustom
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED, TopAbs_SHELL, TopAbs_SOLID
from OCP.TopExp import TopExp
from OCP.TopoDS import TopoDS
from OCP.collections import (
    IndexedDataMap_TopoDS_Shape_List_TopoDS_Shape_TopTools_ShapeMapHasher as EdgeFaces,
    IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as Shapes,
)

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "onshape-referee"))
import occt_mass  # noqa: E402

TOLERANCE = 1e-6
KINK_DEGREES = 0.1


def listed(shape, kind):
    seen = Shapes()
    TopExp.MapShapes_s(shape, kind, seen)
    return [seen.FindKey(i) for i in range(1, seen.Extent() + 1)]


def normal(face, edge, t):
    uv = BRepAdaptor_Curve2d(edge, face).Value(t)
    props = BRepLProp_SLProps(BRepAdaptor_Surface(face), uv.X(), uv.Y(), 1, 1e-9)
    if not props.IsNormalDefined():
        return None
    n = props.Normal()
    sign = -1.0 if face.Orientation() == TopAbs_REVERSED else 1.0
    return (sign * n.X(), sign * n.Y(), sign * n.Z())


def creases(shape):
    """For every edge between two faces: the most it turns by, in degrees,
    and points along it."""
    pairs = EdgeFaces()
    TopExp.MapShapesAndAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, pairs)
    found = []
    for i in range(1, pairs.Extent() + 1):
        edge = TopoDS.Edge(pairs.FindKey(i))
        faces = [TopoDS.Face(f) for f in pairs.FindFromIndex(i)]
        if len(faces) != 2 or BRep_Tool.Degenerated_s(edge):
            continue
        first, last = BRep_Tool.Range_s(edge)
        curve, worst, points = BRepAdaptor_Curve(edge), 0.0, []
        for k in range(1, 8):
            t = first + (last - first) * k / 8.0
            p = curve.Value(t)
            points.append((p.X(), p.Y(), p.Z()))
            a, b = normal(faces[0], edge, t), normal(faces[1], edge, t)
            if a and b:
                dot = max(-1.0, min(1.0, sum(x * y for x, y in zip(a, b))))
                worst = max(worst, math.degrees(math.acos(dot)))
        found.append((worst, points))
    return found


def second_opinion(path):
    program = os.environ.get("WORKFLOW_SECOND_MASS")
    if not program:
        return {}
    try:
        ran = subprocess.run([program, str(path)], capture_output=True, text=True, timeout=60)
        said = json.loads(ran.stdout)
        return {"second_volume": said["volume"], "second_area": said["area"]}
    except Exception as error:
        return {"second_error": f"{type(error).__name__}: {error}"[:120]}


def measure(path, may_be_sharp):
    """What is in a STEP file. `may_be_sharp(points)` says of an edge whether
    the finished part is meant to have a corner there. Where it has a `ceiling`,
    creases of more degrees than that are corners too."""
    reader = STEPControl_Reader()
    if reader.ReadFile(str(path)) != IFSelect_RetDone:
        return {"read": False}
    reader.TransferRoots()
    shape = reader.OneShape()
    if shape.IsNull():
        return {"read": False}
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, volume, True, False, True)
    BRepGProp.SurfaceProperties_s(shape, area)
    try:
        exact = occt_mass.properties(ShapeCustom.ConvertToBSpline_s(shape, True, True, True, False))
        volume_found, area_found, how = exact.volume, exact.area, exact.method
    except Exception as error:
        volume_found, area_found, how = math.nan, math.nan, f"{type(error).__name__}: {error}"[:200]
    edges = creases(shape)
    ceiling = getattr(may_be_sharp, "ceiling", math.inf)
    smooth = [angle for angle, points in edges if angle <= ceiling and not may_be_sharp(points)]
    return {
        "read": True,
        "valid": bool(BRepCheck_Analyzer(shape).IsValid()),
        "solids": len(listed(shape, TopAbs_SOLID)),
        "shells": len(listed(shape, TopAbs_SHELL)),
        "faces": len(listed(shape, TopAbs_FACE)),
        "edges": len(listed(shape, TopAbs_EDGE)),
        "volume": volume_found,
        "area": area_found,
        "integration": how,
        "stock_volume": volume.Mass(),
        "stock_area": area.Mass(),
        **second_opinion(path),
        "smooth_edges": len(smooth),
        "worst_kink_degrees": max(smooth, default=0.0),
    }


def grade(found, volume, area):
    """`pass`, or `wrong` and why."""
    if not found.get("read"):
        return "wrong", "the STEP file does not read back"
    why = []
    if not found["valid"]:
        why.append("not a valid shape")
    if found["solids"] != 1:
        why.append(f"{found['solids']} solids")
    for name, want in (("volume", volume), ("area", area)):
        off = abs(found[name] - want) / abs(want)
        found[f"{name}_error"] = off
        if math.isnan(off):
            why.append(f"{name} cannot be measured ({found['integration']})")
        elif not off <= TOLERANCE:
            why.append(f"{name} off by {off:.1e}")
    if found["worst_kink_degrees"] > KINK_DEGREES:
        why.append(f"a {found['worst_kink_degrees']:.2g} degree kink")
    return ("wrong", "; ".join(why)) if why else ("pass", "")
