"""Independent OCCT STEP geometry, orientation, area and layer-volume checks."""
import argparse
import json
import math
from pathlib import Path
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID, TopAbs_REVERSED
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.gp import gp_Pnt, gp_Vec

parser = argparse.ArgumentParser()
parser.add_argument("--output", default=".referee/closed-constant-fields")
parser.add_argument("--record-baseline", action="store_true")
args = parser.parse_args()
out = Path(args.output)
def read(name):
    reader = STEPControl_Reader()
    assert reader.ReadFile(str(out / name)) == IFSelect_RetDone
    assert reader.TransferRoots() > 0
    shape = reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(), name
    return shape
def count(shape, kind):
    explorer = TopExp_Explorer(shape, kind)
    n = 0
    while explorer.More():
        n += 1
        explorer.Next()
    return n
def single_face(shape):
    assert count(shape, TopAbs_FACE) == 1 and count(shape, TopAbs_SOLID) == 0
    return TopoDS.Face_s(TopExp_Explorer(shape, TopAbs_FACE).Current())

report = []
cases = json.loads((out / "cases.json").read_text())
assert len(cases) == 24
for row in cases:
    if args.record_baseline and not row["accepted"]:
        continue
    source = single_face(read(row["source"]))
    source_properties = GProp_GProps()
    BRepGProp.SurfaceProperties_s(source, source_properties, 1e-10, False)
    source_area_error = abs(source_properties.Mass() - row["expected_source_area"]) / row["expected_source_area"]
    assert source_area_error < 1e-7, (row["key"], "restored area", source_area_error)
    shifted_shape = read(row["offset"])
    offset = single_face(shifted_shape)
    assert source.Orientation() == offset.Orientation()
    a, b = BRep_Tool.Surface_s(source), BRep_Tool.Surface_s(offset)
    sign = -1 if source.Orientation() == TopAbs_REVERSED else 1
    errors = []
    for i in range(19):
        for j in range(17):
            u = row["u"][0] + (row["u"][1]-row["u"][0])*(i+.3)/19
            v = row["v"][0] + (row["v"][1]-row["v"][0])*(j+.3)/17
            point, du, dv = gp_Pnt(), gp_Vec(), gp_Vec()
            a.D1(u, v, point, du, dv)
            normal = du.Crossed(dv)
            normal.Normalize()
            normal.Multiply(sign * row["distance"])
            target = point.Translated(normal)
            projection = GeomAPI_ProjectPointOnSurf(target, b)
            assert projection.NbPoints() > 0, (row["key"], i, j, target.X(), target.Y(), target.Z(), b.DynamicType().Name())
            errors.append(projection.LowerDistance())
    assert max(errors) < 1e-6, (row["key"], max(errors))
    props = GProp_GProps()
    BRepGProp.SurfaceProperties_s(shifted_shape, props, 1e-10, False)
    area_error = abs(props.Mass() - row["expected_area"]) / row["expected_area"]
    assert area_error < 1e-7, (row["key"], "area", area_error)
    result = dict(key=row["key"], valid=True, samples=len(errors),
                  max_offset_error=max(errors), relative_area_error=area_error,
                  relative_source_area_error=source_area_error)
    if "layer" in row:
        layer = read(row["layer"])
        assert count(layer, TopAbs_SOLID) == 1
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(layer, props, 1e-10, False, False)
        volume = props.Mass()
        relative = abs(volume - row["expected_volume"]) / row["expected_volume"]
        if not args.record_baseline:
            assert volume > 0 and relative < 1e-7, (row["key"], volume, relative)
        result.update(solid_count=1, relative_volume_error=relative,
                      volume_budget_pass=volume > 0 and relative < 1e-7)
    report.append(result)
(out / "referee.json").write_text(json.dumps(report, indent=2) + "\n")
if args.record_baseline:
    print("BASELINE", len(report), "cases,", sum(r["volume_budget_pass"] for r in report), "volume-budget passes")
else:
    print("OCCT passed", len(report), "closed constant-field offsets")
