"""The teddy bear round test in Open CASCADE, as the local referee kernel.

Builds three square legs of side and length 2*scale from a shared cube and
asks BRepFilletAPI_MakeFillet for rounds of radius scale on chosen edges at
the six-edge middle vertex. Prints one JSON line per attempt and writes a
STEP file for each solid it gets.

    .referee/venv/bin/python -B demos/fillets/occt_teddy.py OUT_DIR [SCALE]
"""
import json
import sys
import time
from pathlib import Path

from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
from OCP.BRepGProp import BRepGProp
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
from OCP.BRep import BRep_Tool
from OCP.GProp import GProp_GProps
from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SOLID
from OCP.TopExp import TopExp, TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt


def teddy(s, l):
    def box(x, y, z, dx, dy, dz):
        return BRepPrimAPI_MakeBox(gp_Pnt(x, y, z), dx, dy, dz).Shape()

    shape = box(0, 0, 0, s, s, s)
    for leg in (box(s, 0, 0, l, s, s), box(0, s, 0, s, l, s), box(0, 0, s, s, s, l)):
        shape = BRepAlgoAPI_Fuse(shape, leg).Shape()
    unify = ShapeUpgrade_UnifySameDomain(shape, True, True, True)
    unify.Build()
    return unify.Shape()


def middle_edges(shape, s):
    convex, concave = [], []
    seen = []
    it = TopExp_Explorer(shape, TopAbs_EDGE)
    while it.More():
        edge = TopoDS.Edge(it.Current())
        it.Next()
        if any(edge.IsSame(e) for e in seen):
            continue
        seen.append(edge)
        ends = [BRep_Tool.Pnt_s(TopExp.FirstVertex_s(edge)), BRep_Tool.Pnt_s(TopExp.LastVertex_s(edge))]
        middle = gp_Pnt(s, s, s)
        near = [p.Distance(middle) < 1e-9 * s for p in ends]
        if not any(near):
            continue
        other = ends[1] if near[0] else ends[0]
        outward = (other.X() - s) + (other.Y() - s) + (other.Z() - s)
        (convex if outward > 0 else concave).append(edge)
    return convex, concave


def count(shape, kind):
    n, it = 0, TopExp_Explorer(shape, kind)
    while it.More():
        n += 1
        it.Next()
    return n


def measure(shape):
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, volume, True, False, True)
    BRepGProp.SurfaceProperties_s(shape, area)
    return volume.Mass(), area.Mass()


def attempt(name, out, shape, edges, radius):
    start = time.perf_counter()
    row = {"case": name, "kernel": "occt"}
    try:
        fillet = BRepFilletAPI_MakeFillet(shape)
        for edge in edges:
            fillet.Add(radius, edge)
        fillet.Build()
        if not fillet.IsDone():
            raise RuntimeError("BRepFilletAPI_MakeFillet is not done")
        result = fillet.Shape()
        row["seconds"] = time.perf_counter() - start
        volume, area = measure(result)
        row.update(
            status="ok",
            valid=bool(BRepCheck_Analyzer(result).IsValid()),
            solids=count(result, TopAbs_SOLID),
            faces=count(result, TopAbs_FACE),
            volume=volume,
            area=area,
        )
        writer = STEPControl_Writer()
        writer.Transfer(result, STEPControl_AsIs)
        writer.Write(str(out / f"{name}.step"))
    except Exception as error:  # OCCT raises Standard_Failure subclasses
        row.setdefault("seconds", time.perf_counter() - start)
        row.update(status="refused", reason=f"{type(error).__name__}: {error}"[:200])
    print(json.dumps(row), flush=True)
    return row


def sharp_near(shape, middle, reach):
    """Edges whose faces meet at an angle and which pass within `reach` of
    `middle`: what the edges not yet rounded have become after one step."""
    from occt_check_step import EdgeFaces, normal

    pairs = EdgeFaces()
    TopExp.MapShapesAndAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, pairs)
    found = []
    for i in range(1, pairs.Extent() + 1):
        edge = TopoDS.Edge(pairs.FindKey(i))
        faces = [TopoDS.Face(f) for f in pairs.FindFromIndex(i)]
        if len(faces) != 2 or BRep_Tool.Degenerated_s(edge):
            continue
        first, last = BRep_Tool.Range_s(edge)
        curve = BRep_Tool.Curve_s(edge, 0.0, 1.0)
        close = any(
            curve.Value(first + (last - first) * k / 8.0).Distance(middle) < reach for k in range(9)
        )
        a, b = (normal(f, edge, 0.5 * (first + last)) for f in faces)
        if close and a and b and sum(x * y for x, y in zip(a, b)) < 0.9998:
            found.append(edge)
    return found


def staged(name, out, shape, first, scale):
    """Rounds one family, then whatever is still sharp near the middle: the
    two steps a user can take by hand to choose the order."""
    try:
        fillet = BRepFilletAPI_MakeFillet(shape)
        for edge in first:
            fillet.Add(scale, edge)
        fillet.Build()
        if not fillet.IsDone():
            raise RuntimeError("first step is not done")
        once = fillet.Shape()
    except Exception as error:
        row = {"case": name, "kernel": "occt", "status": "refused", "reason": f"first step: {error}"[:200]}
        print(json.dumps(row), flush=True)
        return row
    rest = sharp_near(once, gp_Pnt(2 * scale, 2 * scale, 2 * scale), 1.9 * scale)
    if not rest:
        row = {"case": name, "kernel": "occt", "status": "refused", "reason": "no sharp edges left near the middle"}
        print(json.dumps(row), flush=True)
        return row
    row = attempt(name, out, once, rest, scale)
    row["second_step_edges"] = len(rest)
    return row


def main():
    out = Path(sys.argv[1])
    scale = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
    out.mkdir(parents=True, exist_ok=True)
    s = l = 2 * scale
    shape = teddy(s, l)
    volume, area = measure(shape)
    print(json.dumps({"case": "teddy-unrounded", "kernel": "occt", "faces": count(shape, TopAbs_FACE), "volume": volume, "area": area}))
    convex, concave = middle_edges(shape, s)
    assert len(convex) == 3 and len(concave) == 3, (len(convex), len(concave))
    attempt("teddy-all-six", out, shape, convex + concave, scale)
    attempt("teddy-convex-only", out, shape, convex, scale)
    attempt("teddy-concave-only", out, shape, concave, scale)
    staged("teddy-convex-then-concave", out, shape, convex, scale)
    staged("teddy-concave-then-convex", out, shape, concave, scale)


if __name__ == "__main__":
    main()
