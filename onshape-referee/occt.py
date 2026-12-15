"""Offline black-box referee. Only generated synthetic fixtures enter OCCT."""
import argparse
import subprocess
import json
from io import BytesIO
from importlib.metadata import PackageNotFoundError, version
from math import dist, pi
import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory

from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer, BRepFilletAPI_MakeFillet
from OCP.BRepGProp import BRepGProp
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone,
                             BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakeSphere,
                             BRepPrimAPI_MakeTorus)
from OCP.GeomAbs import GeomAbs_Intersection
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.STEPControl import (STEPControl_AsIs, STEPControl_Controller,
                             STEPControl_Reader, STEPControl_Writer)
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SOLID, TopAbs_VERTEX
from OCP.TopExp import TopExp
from OCP.collections import IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as ShapeIndex
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

import referee as r


def entities(shape, kind):
    index = ShapeIndex()
    TopExp.MapShapes_s(shape, kind, index)
    return index


def build(name):
    # Independent constructions in millimetres.
    if name == "mirror":
        from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
        from OCP.gp import gp_Trsf
        base = build("block")
        transform = gp_Trsf()
        transform.SetMirror(gp_Ax2(gp_Pnt(20, 0, 0), gp_Dir(1, 0, 0)))
        mirrored = BRepBuilderAPI_Transform(base, transform, True).Shape()
        union = BRepAlgoAPI_Fuse(base, mirrored)
        union.SimplifyResult()
        return union.Shape()
    if name == "stair":
        base = build("block")
        for i in (1, 2):
            corner = gp_Pnt(-20+30*i, -15+10*i, 0)
            copy = BRepPrimAPI_MakeBox(corner, 40., 30., 20.).Shape()
            union = BRepAlgoAPI_Fuse(base, copy)
            union.SimplifyResult()
            base = union.Shape()
        return base
    if name == "imprint":
        from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
        from OCP.BRepFeat import BRepFeat_SplitShape
        from OCP.collections import Sequence_TopoDS_Shape
        base = build("block")
        ball = BRepPrimAPI_MakeSphere(gp_Pnt(3, -2, 23), 5.).Shape()
        section = BRepAlgoAPI_Section(base, ball).Shape()
        edges = entities(section, TopAbs_EDGE)
        ring = Sequence_TopoDS_Shape()
        for i in range(1, edges.Extent()+1):
            ring.Append(edges.FindKey(i))
        split = BRepFeat_SplitShape(base)
        split.Add(ring)
        split.Build()
        return split.Shape()
    if name in ("halfcone", "hemisphere"):
        blank = BRepPrimAPI_MakeCone(10., 0., 20.).Shape() if name == "halfcone" else build("sphere")
        half = BRepPrimAPI_MakeBox(gp_Pnt(-30, 0, -30), 60., 30., 60.).Shape()
        return BRepAlgoAPI_Common(blank, half).Shape()
    if name == "cap":
        axis = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(1, 2, 2))
        return BRepPrimAPI_MakeSphere(axis, 20., pi/6, pi/2).Shape()
    if name == "rejoined":
        blank = build("cylinder")
        box = BRepPrimAPI_MakeBox(gp_Pnt(0, -20, -5), 20., 40., 60.).Shape()
        a = BRepAlgoAPI_Common(blank, box).Shape()
        b = BRepAlgoAPI_Cut(blank, box).Shape()
        union = BRepAlgoAPI_Fuse(a, b)
        union.SimplifyResult()
        return union.Shape()
    if name == "sphere":
        return BRepPrimAPI_MakeSphere(15.).Shape()
    if name == "block":
        return BRepPrimAPI_MakeBox(gp_Pnt(-20, -15, 0), 40., 30., 20.).Shape()
    if name in ("cylinder", "spline"):
        return BRepPrimAPI_MakeCylinder(10., 50.).Shape()
    if name == "cone":
        return BRepPrimAPI_MakeCone(20., 10., 30.).Shape()
    if name == "sector":
        return BRepPrimAPI_MakeCone(20., 10., 30., 2*pi/3).Shape()
    if name == "tilted":
        axis = gp_Ax2(gp_Pnt(-10, 20, 5), gp_Dir(3, -4, 12))
        return BRepPrimAPI_MakeCone(axis, 11., 0., 39.).Shape()
    if name == "torus":
        return BRepPrimAPI_MakeTorus(30., 5.).Shape()
    if name == "bore":
        plate = BRepPrimAPI_MakeBox(gp_Pnt(-30, -20, 0), 60., 40., 10.).Shape()
        axis = gp_Ax2(gp_Pnt(10, 5, -5), gp_Dir(0, 0, 1))
        tool = BRepPrimAPI_MakeCylinder(axis, 5., 20.).Shape()
        return BRepAlgoAPI_Cut(plate, tool).Shape()
    if name in ("shell", "lens", "union"):
        a = BRepPrimAPI_MakeSphere(20.).Shape()
        if name == "shell":
            return BRepAlgoAPI_Cut(a, BRepPrimAPI_MakeSphere(18.).Shape()).Shape()
        b = BRepPrimAPI_MakeSphere(gp_Pnt(0, 0, 24), 20.).Shape()
        op = BRepAlgoAPI_Common if name == "lens" else BRepAlgoAPI_Fuse
        return op(a, b).Shape()
    if name == "offset":
        maker = BRepOffsetAPI_MakeOffsetShape()
        maker.PerformByJoin(build("cone"), 2., 1e-7, Join=GeomAbs_Intersection)
        return maker.Shape()
    if name in ("dbar", "dbarcut", "rodfoot", "dbarbevel", "dbarrim"):
        from OCP.BRepAdaptor import BRepAdaptor_Curve
        from OCP.GeomAbs import GeomAbs_Line, GeomAbs_Circle
        if name != "rodfoot":
            blank = BRepAlgoAPI_Cut(BRepPrimAPI_MakeCylinder(10., 30.).Shape(),
                                    BRepPrimAPI_MakeBox(gp_Pnt(5, -20, -10), 20., 40., 50.).Shape()).Shape()
            along, radius = (0, 0, 1), 2.
        else:
            plate = BRepPrimAPI_MakeBox(gp_Pnt(-20, -20, -10), 40., 40., 10.).Shape()
            rod = BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(-20, 0, 4), gp_Dir(1, 0, 0)), 10., 40.).Shape()
            union = BRepAlgoAPI_Fuse(plate, rod)
            union.SimplifyResult()
            blank = union.Shape()
            along, radius = (1, 0, 0), 2.5
        maker = (BRepFilletAPI_MakeChamfer if name in ("dbarcut", "dbarbevel") else BRepFilletAPI_MakeFillet)(blank)
        edges = entities(blank, TopAbs_EDGE)
        for i in range(1, edges.Extent()+1):
            edge = TopoDS.Edge(edges.FindKey(i))
            curve = BRepAdaptor_Curve(edge)
            if name in ("dbarbevel", "dbarrim"):
                if curve.GetType() == GeomAbs_Circle:
                    maker.Add(radius, edge)
                continue
            if curve.GetType() != GeomAbs_Line:
                continue
            d = curve.Line().Direction()
            if abs(abs(d.X()*along[0] + d.Y()*along[1] + d.Z()*along[2]) - 1) > 1e-9:
                continue
            p = curve.Value(curve.FirstParameter())
            if name == "rodfoot" and not (abs(p.Z()) < 1e-9 and abs(p.Y()) < 10):
                continue
            maker.Add(radius, edge)
        return maker.Shape()
    if name == "ellcorner":
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon
        from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
        from OCP.gp import gp_Vec
        polygon = BRepBuilderAPI_MakePolygon()
        for x, y in [(0, 0), (40, 0), (40, 20), (20, 20), (20, 40), (0, 40)]:
            polygon.Add(gp_Pnt(x, y, 0))
        polygon.Close()
        face = BRepBuilderAPI_MakeFace(polygon.Wire()).Face()
        blank = BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, 30)).Shape()
        maker = BRepFilletAPI_MakeFillet(blank)
        edges = entities(blank, TopAbs_EDGE)
        for i in range(1, edges.Extent()+1):
            edge = edges.FindKey(i)
            ends = entities(edge, TopAbs_VERTEX)
            if any(dist(BRep_Tool.Pnt_s(TopoDS.Vertex(ends.FindKey(j))).Coord(), (20, 20, 30)) < 1e-9
                   for j in range(1, ends.Extent()+1)):
                maker.Add(5., TopoDS.Edge(edge))
        return maker.Shape()
    if name in ("rrplate", "rrbevel"):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
        from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
        from OCP.GC import GC_MakeArcOfCircle
        from OCP.gp import gp_Vec
        hx, hy, rr, a, b = 20., 15., 5., 15., 10.
        s = 2 ** -0.5
        wire = BRepBuilderAPI_MakeWire()
        for kind, *pts in [
            ("l", (-a, -hy), (a, -hy)), ("c", (a, -hy), (a + rr*s, -b - rr*s), (hx, -b)),
            ("l", (hx, -b), (hx, b)), ("c", (hx, b), (a + rr*s, b + rr*s), (a, hy)),
            ("l", (a, hy), (-a, hy)), ("c", (-a, hy), (-a - rr*s, b + rr*s), (-hx, b)),
            ("l", (-hx, b), (-hx, -b)), ("c", (-hx, -b), (-a - rr*s, -b - rr*s), (-a, -hy)),
        ]:
            q = [gp_Pnt(x, y, 0) for x, y in pts]
            if kind == "l":
                wire.Add(BRepBuilderAPI_MakeEdge(q[0], q[1]).Edge())
            else:
                wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*q).Value()).Edge())
        face = BRepBuilderAPI_MakeFace(wire.Wire()).Face()
        blank = BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, 10)).Shape()
        maker = (BRepFilletAPI_MakeChamfer if name == "rrbevel" else BRepFilletAPI_MakeFillet)(blank)
        edges = entities(blank, TopAbs_EDGE)
        for i in range(1, edges.Extent()+1):
            edge = edges.FindKey(i)
            ends = entities(edge, TopAbs_VERTEX)
            if all(abs(BRep_Tool.Pnt_s(TopoDS.Vertex(ends.FindKey(j))).Z() - 10) < 1e-9
                   for j in range(1, ends.Extent()+1)):
                maker.Add(2., TopoDS.Edge(edge))
        return maker.Shape()
    if name in ("chamfer", "rounded", "rims"):
        blank = build("block") if name == "rounded" else BRepPrimAPI_MakeCylinder(20., 30.).Shape()
        fillet = BRepFilletAPI_MakeChamfer if name == "chamfer" else BRepFilletAPI_MakeFillet
        maker = fillet(blank)
        edges = entities(blank, TopAbs_EDGE)
        for i in range(1, edges.Extent()+1):
            edge = TopoDS.Edge(edges.FindKey(i))
            if name != "rounded" and entities(edge, TopAbs_VERTEX).Extent() != 1:
                continue  # omit the seam
            maker.Add(3. if name == "rounded" else 2., edge)
        return maker.Shape()
    raise ValueError(name)


def export_step(shape):
    writer = STEPControl_Writer()
    stream = BytesIO()
    if (writer.Transfer(shape, STEPControl_AsIs) != IFSelect_RetDone
            or writer.WriteStream(stream) != IFSelect_RetDone):
        raise ValueError("OCCT export failed")
    return stream.getvalue()


def read_step(raw):
    with TemporaryDirectory() as tmp:
        file = Path(tmp) / "fixture.step"
        file.write_bytes(raw)
        reader = STEPControl_Reader()
        if reader.ReadFile(str(file)) != IFSelect_RetDone or reader.TransferRoots() != 1:
            raise ValueError("STEP transfer failed")
        return reader.OneShape()


def check_pmi(raw, route):
    """Check the imported annotations and the distinct faces they target."""
    from math import isclose
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.collections import Sequence_TDF_Label
    from OCP.GeomAbs import GeomAbs_Plane, GeomAbs_Cylinder
    from OCP.STEPCAFControl import STEPCAFControl_Reader
    from OCP.TCollection import TCollection_ExtendedString
    from OCP.TDF import TDF_AttributeIterator
    from OCP.TDocStd import TDocStd_Document
    from OCP.XCAFDimTolObjects import (
        XCAFDimTolObjects_GeomToleranceType_Parallelism as parallel,
        XCAFDimTolObjects_GeomToleranceType_Perpendicularity as perpendicular,
        XCAFDimTolObjects_GeomToleranceType_Flatness as flatness,
        XCAFDimTolObjects_GeomToleranceType_CircularityOrRoundness as roundness,
        XCAFDimTolObjects_GeomToleranceType_ProfileOfSurface as profile,
        XCAFDimTolObjects_GeomToleranceType_Cylindricity as cylindricity,
    )
    from OCP.XCAFDoc import (XCAFDoc_DocumentTool, XCAFDoc_DimTolTool,
                             XCAFDoc_Datum, XCAFDoc_GeomTolerance, XCAFDoc_ShapeTool)

    doc = TDocStd_Document(TCollection_ExtendedString("BinXCAF"))
    with TemporaryDirectory() as tmp:
        file = Path(tmp) / "pmi.step"
        file.write_bytes(raw)
        reader = STEPCAFControl_Reader()
        reader.SetGDTMode(True)
        if reader.ReadFile(str(file)) != IFSelect_RetDone or not reader.Transfer(doc):
            raise ValueError("STEPCAF transfer failed")
    labels = Sequence_TDF_Label()
    XCAFDoc_DocumentTool.DimTolTool_s(doc.Main()).GetGeomToleranceLabels(labels)
    count = 2 if route == "datum" else 3
    if labels.Length() != count:
        raise ValueError(f"expected {count} tolerances, found {labels.Length()}")
    seen = []
    expected = {
        "datum": {(0, 0, 20): (parallel, 0.02), (20, 0, 10): (perpendicular, 0.03)},
        "pmi": {GeomAbs_Plane: (flatness, 0.02), GeomAbs_Cylinder: (cylindricity, 0.04)},
        "profile": {GeomAbs_Plane: (profile, 0.03), GeomAbs_Cylinder: (roundness, 0.01)},
    }[route]
    def centre(face):
        props = GProp_GProps()
        BRepGProp.SurfaceProperties_s(face, props, 1e-11)
        return tuple(round(v, 7) for v in props.CentreOfMass().Coord())

    for i in range(1, count + 1):
        label = labels.Value(i)
        first, second = Sequence_TDF_Label(), Sequence_TDF_Label()
        if (not XCAFDoc_DimTolTool.GetRefShapeLabel_s(label, first, second)
                or first.Length() != 1 or second.Length()):
            raise ValueError("expected a single PMI target")
        face = XCAFDoc_ShapeTool.GetShape_s(first.Value(1))
        if face.ShapeType() != TopAbs_FACE or any(face.IsSame(f) for f in seen):
            raise ValueError("missing or repeated PMI face")
        seen.append(face)
        if route == "datum":
            kind, mm = expected[centre(face)]
            refs = Sequence_TDF_Label()
            XCAFDoc_DimTolTool.GetDatumOfTolerLabels_s(label, refs)
            if refs.Length() != 1:
                raise ValueError(f"expected one datum, found {refs.Length()}")
            base = refs.Value(1)
            attrs = TDF_AttributeIterator(base)
            while attrs.More() and not isinstance(attrs.Value(), XCAFDoc_Datum):
                attrs.Next()
            if not attrs.More() or attrs.Value().GetObject().GetName().ToCString() != "A":
                raise ValueError("missing datum A")
            targets = Sequence_TDF_Label()
            if (not XCAFDoc_DimTolTool.GetRefShapeLabel_s(base, targets, second)
                    or targets.Length() != 1 or second.Length()
                    or centre(XCAFDoc_ShapeTool.GetShape_s(targets.Value(1))) != (0, 0, 0)):
                raise ValueError("datum A must reference the bottom face")
        else:
            kind, mm = expected[BRepAdaptor_Surface(TopoDS.Face(face)).GetType()]
        attrs = TDF_AttributeIterator(label)
        while attrs.More() and not isinstance(attrs.Value(), XCAFDoc_GeomTolerance):
            attrs.Next()
        if not attrs.More():
            raise ValueError("missing geometric tolerance attribute")
        spec = attrs.Value().GetObject()
        if spec.GetType() != kind or not isclose(spec.GetValue(), mm, abs_tol=1e-10):
            raise ValueError(f"unexpected tolerance {spec.GetType()} {spec.GetValue()} mm")


def imprint_disc(shape):
    # The imprint does not change the solid's mass. Check the new
    # circular region itself, including its off-centre position.
    faces = entities(shape, TopAbs_FACE)
    matches = 0
    for i in range(1, faces.Extent()+1):
        props = GProp_GProps()
        BRepGProp.SurfaceProperties_s(faces.FindKey(i), props, 1e-11)
        if abs(props.Mass() - 16*pi) < 1e-7 and dist(props.CentreOfMass().Coord(), (3, -2, 20)) < 1e-7:
            matches += 1
    return matches == 1


def measure(shape):
    if shape.IsNull() or entities(shape, TopAbs_SOLID).Extent() != 1:
        raise ValueError("expected one solid")
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, volume, 1e-14)
    BRepGProp.SurfaceProperties_s(shape, area, 1e-11)
    centre, tensor = volume.CentreOfMass(), volume.MatrixOfInertia()
    counts = [entities(shape, k).Extent() for k in (TopAbs_FACE, TopAbs_EDGE, TopAbs_VERTEX)]
    values = counts + [volume.Mass()*1e-9, area.Mass()*1e-6]
    values.extend(centre.Coord(i)*1e-3 for i in range(1, 4))
    values.extend(tensor.Value(i, j)*1e-15 for i in range(1, 4) for j in range(1, 4))
    return BRepCheck_Analyzer(shape).IsValid(), values


# Extra raw edges and vertices relative to OpenKernel's seam-free B-rep.
# Count them explicitly so an unexpected split still fails the comparison.
EXTRA = {
    "variable": (0, 0), "vertexblend": (0, 0), "rolledtray": (16, 0),
    "imprint": (0, 1), "mirror": (0, 0), "stair": (0, 0),
    "halfcone": (1, 0), "hemisphere": (3, 2), "cap": (2, 2), "rejoined": (1, 2),
    "block": (0, 0), "sector": (0, 0), "sphere": (3, 2), "torus": (2, 1),
    "cone": (1, 2), "cylinder": (1, 2), "spline": (1, 2), "offset": (1, 2),
    "tilted": (2, 1), "bore": (1, 2), "shell": (6, 4), "rims": (3, 4),
    "chamfer": (3, 4), "lens": (4, 3), "union": (4, 3), "rounded": (8, 0),
    "dbar": (0, 0), "dbarcut": (0, 0), "rodfoot": (0, 0), "rrplate": (0, 0),
    "dbarrim": (0, 0), "dbarbevel": (0, 0), "rrbevel": (0, 0), "ellcorner": (0, 0),
}


def compare(name, route, expected, valid, actual):
    de, dv = EXTRA[name]
    if name == "hemisphere" and route == "step":
        de = 2  # a single latitude instead of two meridians
    if route == "return":
        # Preserve the two explicit meridians of the intersection,
        # while dropping paired coordinate seams.
        de, dv = (1, 2) if name == "hemisphere" else (0, 0)
    reference = expected.copy()
    reference[1] += de
    reference[2] += dv
    ok, row = r.compare(reference, actual)
    return valid and ok, row if valid else row.rsplit("|", 1)[0] + "| INVALID"


def check_schema(raw, schema):
    header = raw.split(b"ENDSEC;", 1)[0]
    label = b"AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF" if schema == "ap242" else b"AUTOMOTIVE_DESIGN"
    if label not in header.partition(b"FILE_SCHEMA")[2]:
        raise ValueError(f"unexpected STEP schema, expected {schema}")


def run(names, cache, schema="ap214"):
    # OCCT stores the writer choice globally. Set it before the first writer
    # and separate native exports even when the solid itself is identical.
    STEPControl_Controller.Init_s()
    setting = "AP242DIS" if schema == "ap242" else "AP214IS"
    if not Interface_Static.SetCVal_s("write.step.schema", setting):
        raise ValueError(f"cannot select {schema}")
    cache = cache / schema
    cache.mkdir(parents=True, exist_ok=True)
    try:
        release = version("cadquery-ocp")
    except PackageNotFoundError:
        release = "novtk-" + version("cadquery-ocp-novtk")
    code = Path(__file__).read_bytes()
    passed = True
    for name in names:
        # For these fixtures compare the transferred solid against the
        # analytic model. There is no separate native construction.
        transfer_only = name in ("variable", "vertexblend", "rolledtray")
        routes = {} if transfer_only else {"build": name.encode()}
        if name == "dbarrim":
            # OCCT 8 does not evaluate this CSG tree. Compare the
            # OpenKernel reconstruction with the direct fillet and use
            # that reconstruction as the reference for the native build.
            direct, data = r.fixture(name, "ap242-cut" if schema == "ap242" else "step-cut")
            check_schema(data, schema)
            expected = json.loads(subprocess.check_output(
                [r.BIN, "read-cut"], input=data, env={}, timeout=30))
            ok, row = r.compare(direct, expected)
            print(f"| {name} | local CSG | {row} |", flush=True)
            passed &= ok
        else:
            expected, raw = r.fixture(name, "ap242" if schema == "ap242" else "step")
            check_schema(raw, schema)
            routes["step"] = raw
        if schema == "ap242" and name in ("block", "cylinder", "dbarcut"):
            # A reader must not count the display mesh as a second body.
            _, mesh = r.fixture(name, "ap242-mesh")
            check_schema(mesh, schema)
            if b"TRIANGULATED_SURFACE_SET(" not in mesh:
                raise ValueError("missing AP242 tessellation")
            routes["mesh"] = mesh
        if schema == "ap242" and name == "block":
            _, datum = r.fixture(name, "ap242-datum")
            check_schema(datum, schema)
            routes["datum"] = datum
        if schema == "ap242" and name == "cylinder":
            for kind in ("pmi", "profile"):
                _, pmi = r.fixture(name, "ap242-" + kind)
                check_schema(pmi, schema)
                routes[kind] = pmi
        for route, data in routes.items():
            key = hashlib.sha256(release.encode() + code + data).hexdigest()
            path = cache / f"{name}-{route}-{key}.json"
            try:
                exchange = path.with_suffix(".step")
                if path.exists() and (route != "build" or exchange.exists()):
                    result = json.loads(path.read_text())
                else:
                    shape = build(name) if route == "build" else read_step(data)
                    if route in ("pmi", "profile", "datum"):
                        check_pmi(data, route)
                    valid, values = measure(shape)
                    if route == "step" and name in ("rolledtray", "rounded"):
                        # Each spherical octant has one degenerate pole
                        # edge in OCCT. Reject any other extra topology.
                        edges = entities(shape, TopAbs_EDGE)
                        poles = sum(BRep_Tool.Degenerated_s(TopoDS.Edge(edges.FindKey(i)))
                                    for i in range(1, edges.Extent() + 1))
                        valid &= poles == EXTRA[name][0]
                    if name == "imprint":
                        valid &= imprint_disc(shape)
                    if route == "build":
                        tmp = path.with_suffix(".step.tmp")
                        output = export_step(shape)
                        check_schema(output, schema)
                        tmp.write_bytes(output)
                        tmp.replace(exchange)
                    result = dict(version=release, valid=valid, values=values)
                    tmp = path.with_suffix(".tmp")
                    tmp.write_text(json.dumps(result, allow_nan=False))
                    tmp.replace(path)
                ok, row = compare(name, route, expected, result["valid"], result["values"])
                print(f"| {name} | {route} | {row} |", flush=True)
                passed &= ok
                if route == "build":
                    # Always exercise the current Rust reader on the cached file.
                    route = "return"
                    output = exchange.read_bytes()
                    check_schema(output, schema)
                    back = r.decode(output, "step")
                    ok, row = compare(name, route, expected, True, back)
                    print(f"| {name} | {route} | {row} |", flush=True)
                    passed &= ok
            except Exception as exc:
                print(f"{name} {route} ERROR {type(exc).__name__}: {exc}", flush=True)
                passed = False
    return passed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", choices=EXTRA, action="append")
    parser.add_argument("--schema", choices=("ap214", "ap242"), default="ap214")
    args = parser.parse_args()
    raise SystemExit(0 if run(args.case or EXTRA, r.ROOT / ".referee/occt", args.schema) else 1)
