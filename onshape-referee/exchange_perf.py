"""Matched in-memory transfers and cold meshes on synthetic AP214 files."""
import argparse
import os
from collections import defaultdict
from io import BytesIO
from pathlib import Path
from statistics import median
from subprocess import check_output
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from OCP.BRep import BRep_Tool
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.BRepTools import BRepTools
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Reader, STEPControl_Writer
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
import occt


def load(raw):
    reader = STEPControl_Reader()
    if reader.ReadStream("fixture.step", BytesIO(raw)) != IFSelect_RetDone or reader.TransferRoots() != 1:
        raise ValueError("STEP import failed")
    return reader.OneShape()


def save(shape):
    writer = STEPControl_Writer()
    out = BytesIO()
    if writer.Transfer(shape, STEPControl_AsIs) != IFSelect_RetDone or writer.WriteStream(out) != IFSelect_RetDone:
        raise ValueError("STEP export failed")
    return out.getvalue()


def cold_mesh(body, parallel, chord_mm=0.5):
    BRepTools.Clean_s(body)
    start = perf_counter_ns()
    mesh = BRepMesh_IncrementalMesh(body, chord_mm, False, 0.2, parallel)
    elapsed = perf_counter_ns() - start
    index = occt.entities(body, occt.TopAbs_FACE)
    if not mesh.IsDone():
        raise ValueError("meshing failed")
    triangles = 0
    for j in range(1, index.Extent() + 1):
        face = TopoDS.Face(index.FindKey(j))
        tri = BRep_Tool.Triangulation_s(face, TopLoc_Location())
        if tri is None or not tri.NbTriangles():
            raise ValueError("empty face")
        triangles += tri.NbTriangles()
    return elapsed, triangles


def stats(times):
    if len(times) != 5:
        raise ValueError("incomplete samples")
    return f"{median(times)/1e6:.3f} ({min(times)/1e6:.3f}–{max(times)/1e6:.3f})"


def run(exe, case, folder, parallel, report):
    file = folder / "input.step"
    lines = check_output([exe, case, file], text=True).splitlines()
    _, faces, volume, area = lines[0].split()
    rust = defaultdict(list)
    native = defaultdict(list)
    for line in lines[1:]:
        key, ns = line.split()
        rust[key].append(int(ns))
    raw = file.read_bytes()

    def verify(body):
        valid, values = occt.measure(body)
        if (not valid or values[0] != int(faces) or abs(values[3] - float(volume)) > 1e-8
                or abs(values[4] - float(area)) > 1e-8):
            raise ValueError((case, valid, values))

    body = load(raw)
    verify(body)
    for i in range(6):
        start = perf_counter_ns()
        result = load(raw)
        read = perf_counter_ns() - start
        verify(result)
        del result
        start = perf_counter_ns()
        data = save(body)
        write = perf_counter_ns() - start
        verify(load(data))
        if i == 0:
            other = folder / "occt.step"
            other.write_bytes(data)
            check_output([exe, case, file, other])
        del data
        elapsed, _ = cold_mesh(body, parallel)
        if i:
            for task, ns in [("step_read", read), ("step_write", write), ("mesh", elapsed)]:
                native[task].append(ns)

    for key in ("step_read", "step_write", "mesh", "xt_read", "xt_write"):
        ref = stats(native[key]) if key in native else "—"
        print(f"| {case} | {faces} | {key} | {stats(rust[key])} | {ref} |", file=report, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("cases", nargs="*", default=["plate", "8", "16", "32"])
    parser.add_argument("--parallel", action="store_true", help="enable OCCT parallel meshing")
    args = parser.parse_args()
    # Keep the native writer’s transfer messages off the Markdown stream.
    report = os.fdopen(os.dup(1), "w")
    os.dup2(2, 1)
    STEPControl_Writer()
    if not Interface_Static.SetCVal_s("write.step.schema", "AP214IS"):
        raise ValueError("cannot select AP214")
    print("| Model | Faces | Task | OpenKernel ms | OCCT ms |", file=report)
    print("|---|---:|---|---:|---:|", file=report)
    with TemporaryDirectory() as tmp:
        for name in args.cases:
            run(args.exe.resolve(), name, Path(tmp), args.parallel, report)
