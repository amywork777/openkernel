#!/usr/bin/env python3
"""Independent local OCCT draft/fillet controls from cached contact_fuzz inputs."""
import argparse
import json
import math
from pathlib import Path
import subprocess

import occt as o
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon, BRepBuilderAPI_Transform
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.gp import gp_Ax1, gp_Trsf, gp_Vec


def reference(kind, params):
    """Build a cone or ruled planar loft directly, then round the top rim."""
    w, d, h, r, x, y, q = params
    slope = (q - 1.5) * 0.08 * w / h
    if kind == "draft_fillet_round":
        blank = o.BRepPrimAPI_MakeCone(w * 0.3, w * 0.3 - slope * h, h).Shape()
        expected_edges = 1
    elif kind == "draft_fillet_block":
        loft = BRepOffsetAPI_ThruSections(True, True, 1e-9)
        for z in (0, h):
            a, b = w / 2 - slope * z, d / 2 - slope * z
            wire = BRepBuilderAPI_MakePolygon()
            for u, v in ((-a, -b), (a, -b), (a, b), (-a, b)):
                wire.Add(o.gp_Pnt(u, v, z))
            wire.Close()
            loft.AddWire(wire.Wire())
        loft.Build()
        blank, expected_edges = loft.Shape(), 4
    else:
        raise ValueError("unsupported independent control")
    edges = o.entities(blank, o.TopAbs_EDGE)
    maker = o.BRepFilletAPI_MakeFillet(blank)
    count = 0
    for i in range(1, edges.Extent() + 1):
        edge = o.TopoDS.Edge(edges.FindKey(i))
        curve = BRepAdaptor_Curve(edge)
        if (abs(curve.Value(curve.FirstParameter()).Z() - h) < 1e-7
                and abs(curve.Value(curve.LastParameter()).Z() - h) < 1e-7):
            maker.Add(min(r, d * 0.15, h * 0.15) * 0.3, edge)
            count += 1
    if count != expected_edges:
        raise ValueError(f"selected {count} rim edges, expected {expected_edges}")
    maker.Build()
    transform = gp_Trsf()
    transform.SetRotation(gp_Ax1(o.gp_Pnt(0, 0, 0), o.gp_Dir(1, 2, 3)), q)
    transform.SetTranslationPart(gp_Vec(x, y, h))
    return BRepBuilderAPI_Transform(maker.Shape(), transform, True).Shape()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    failed = total = 0
    with args.inputs.open() as inputs, args.output.open("x") as out:
        for row in map(json.loads, inputs):
            if row["kind"] not in ("draft_fillet_round", "draft_fillet_block"):
                continue
            result = {k: row[k] for k in ("seed", "index", "kind", "args")}
            try:
                valid, values = o.measure(reference(row["kind"], row["args"]))
                kernel = list(map(float, subprocess.check_output(
                    [args.exe.resolve(), row["kind"], *map(str, row["args"])],
                    text=True, timeout=30).split()))
                expected = values[3:8]
                errors = dict(volume=abs(kernel[0] / expected[0] - 1),
                              area=abs(kernel[1] / expected[1] - 1),
                              centre=math.dist(kernel[2:], expected[2:]))
                result.update(valid=valid, errors=errors,
                              ok=valid and errors["volume"] < 1e-7
                              and errors["area"] < 1e-7 and errors["centre"] < 1e-8)
            except Exception as exc:
                result.update(error=str(exc), ok=False)
            total += 1
            failed += not result["ok"]
            print(json.dumps(result), file=out, flush=True)
            if not result["ok"]:
                print(json.dumps(result), flush=True)
    print(f"{total - failed}/{total} independent OCCT controls passed")
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
