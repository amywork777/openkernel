"""Checked fillet, shell and free-form panel comparisons on shared AP214 files."""
import argparse
from collections import defaultdict
from math import isclose
from pathlib import Path
from statistics import median
from subprocess import check_output
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeThickSolid
from OCP.collections import List_TopoDS_Shape

import occt
from boolean_perf import verify
from exchange_perf import cold_mesh, load, stats


def feature(case, blank):
    if case == "fillet":
        edges = occt.entities(blank, occt.TopAbs_EDGE)
        if edges.Extent() != 12:
            raise ValueError("expected twelve enclosure edges")
        selected = [occt.TopoDS.Edge(edges.FindKey(i)) for i in range(1, 13)]

        def fillet():
            maker = occt.BRepFilletAPI_MakeFillet(blank)
            for edge in selected:
                maker.Add(6., edge)
            maker.Build()
            return maker

        return fillet

    faces = occt.entities(blank, occt.TopAbs_FACE)
    openings = List_TopoDS_Shape()
    for i in range(1, faces.Extent() + 1):
        face = faces.FindKey(i)
        props = occt.GProp_GProps()
        occt.BRepGProp.SurfaceProperties_s(face, props)
        if abs(props.CentreOfMass().Z() - 30.) < 1e-7:
            openings.Append(face)
    if openings.Size() != 1:
        raise ValueError("expected one lid")

    def shell():
        maker = BRepOffsetAPI_MakeThickSolid()
        maker.MakeThickSolidByJoin(blank, openings, -2., 1e-5)
        return maker

    return shell


def run(exe, case, folder, parallel):
    rust, native = defaultdict(list), defaultdict(list)
    props = {}
    for line in check_output([exe, case, folder], text=True).splitlines():
        task, *fields = line.split()
        if task.endswith(".step"):
            props[task] = list(map(float, fields))
        elif task == "faces":
            faces, chord = int(fields[0]), float(fields[1])
        else:
            rust[task].append(int(fields[0]))

    expected = props["result.step"]
    if "input.step" in props:
        blank = load((folder / "input.step").read_bytes())
        verify(blank, props["input.step"])
        apply = feature(case, blank)
        for i in range(6):
            start = perf_counter_ns()
            maker = apply()
            result = maker.Shape()
            elapsed = perf_counter_ns() - start
            if not maker.IsDone():
                raise ValueError(f"{case} failed")
            verify(result, expected)
            del result, maker
            if i:
                native["feature"].append(elapsed)

    raw = (folder / "result.step").read_bytes()
    for i in range(6):
        start = perf_counter_ns()
        part = load(raw)
        elapsed = perf_counter_ns() - start
        if verify(part, expected) != faces:
            raise ValueError("STEP face count changed")
        del part
        if i:
            native["read"].append(elapsed)

    part = load(raw)
    for i in range(6):
        elapsed, count = cold_mesh(part, parallel, chord * 1000)
        volume = occt.GProp_GProps()
        occt.BRepGProp.VolumeProperties_s(part, volume, True, False, True)
        if not isclose(volume.Mass()*1e-9, expected[0], rel_tol=0.01):
            raise ValueError("mesh volume drift")
        if i:
            native["mesh"].append(elapsed)
            native["triangles"].append(count)

    for task in ("feature", "read", "mesh"):
        if task in rust:
            detail = "—"
            if task == "mesh":
                detail = f"{int(median(rust['triangles'][1:]))}/{int(median(native['triangles']))}"
            print(f"| {case} | {faces} | {task} | {stats(rust[task])} | "
                  f"{stats(native[task])} | {detail} |", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("cases", nargs="*", default=["fillet", "tray", "16", "48"])
    parser.add_argument("--parallel", action="store_true", help="enable OCCT parallel meshing")
    args = parser.parse_args()
    print("| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |")
    print("|---|---:|---|---:|---:|---:|")
    for name in args.cases:
        with TemporaryDirectory() as tmp:
            run(args.exe.resolve(), name, Path(tmp), args.parallel)
