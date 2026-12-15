"""Build and mesh matching mechanical parts from synthetic stock offline."""
import argparse
from collections import defaultdict
from math import isclose
import os
from pathlib import Path
from statistics import median
from subprocess import check_output
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.GeomAbs import GeomAbs_Line

import occt
from boolean_perf import verify
from curved_perf import feature
from exchange_perf import cold_mesh, load, stats

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/bench"))
from peak_memory import child_peak


def rounded_bracket(blank):
    edges = occt.entities(blank, occt.TopAbs_EDGE)
    selected = []
    for i in range(1, edges.Extent() + 1):
        edge = occt.TopoDS.Edge(edges.FindKey(i))
        curve = BRepAdaptor_Curve(edge)
        if curve.GetType() == GeomAbs_Line and abs(curve.Line().Direction().Y()) > 1 - 1e-10:
            selected.append(edge)
    if len(selected) != 6:
        raise ValueError("expected six extrusion edges")

    def fillet():
        maker = occt.BRepFilletAPI_MakeFillet(blank)
        for edge in selected:
            maker.Add(3., edge)
        maker.Build()
        return maker

    return fillet


def measure_build(case, folder, props):
    def checked(name):
        shape = load((folder / name).read_bytes())
        verify(shape, props[name])
        return shape

    blank = checked("blank.step")
    first = None
    if case == "bracket":
        first = rounded_bracket(blank)
    elif case in ("housing", "vented"):
        first = feature("tray", blank)
    tools = [(occt.BRepAlgoAPI_Fuse if name.endswith("-add.step") else occt.BRepAlgoAPI_Cut,
              checked(name)) for name in sorted(props) if name[0].isdigit()]

    def build():
        maker = first() if first else None
        for op, tool in tools:
            if maker is not None and not maker.IsDone():
                raise ValueError("intermediate feature failed")
            maker = op(blank if maker is None else maker.Shape(), tool)
        if not maker.IsDone():
            raise ValueError("last feature failed")
        return maker.Shape()

    times = []
    for i in range(6):
        start = perf_counter_ns()
        result = build()
        elapsed = perf_counter_ns() - start
        verify(result, props["result.step"])
        del result
        if i:
            times.append(elapsed)
    return times


def checked_mesh(shape, expected, parallel):
    elapsed, count = cold_mesh(shape, parallel, 0.05)
    volume = occt.GProp_GProps()
    occt.BRepGProp.VolumeProperties_s(shape, volume, True, False, True)
    if not isclose(volume.Mass()*1e-9, expected, rel_tol=0.01):
        raise ValueError("mesh volume drift")
    return elapsed, count


def memory_worker(task, folder, parallel):
    if task == "idle":
        return
    part = load((folder / "result.step").read_bytes())
    valid, values = occt.measure(part)
    if not valid:
        raise ValueError("invalid solid")
    if task == "mesh":
        checked_mesh(part, values[3], parallel)


def memory(args, case, folder):
    if sys.platform not in ("linux", "darwin"):
        raise ValueError("peak RSS requires Linux or macOS")
    for task in ("idle", "read", "mesh"):
        ok = [str(args.exe.resolve()), case, str(folder), task]
        native = [sys.executable, "-B", str(Path(__file__).resolve()), str(args.exe),
                  "--worker", task, "--folder", str(folder)]
        if args.parallel:
            native.append("--parallel")
        peaks = [median(child_peak(cmd, os.environ)[1] for _ in range(args.memory))
                 for cmd in (ok, native)]
        print(f"| {case} | {task} | {peaks[0]:.1f} | {peaks[1]:.1f} |", flush=True)


def run(args, case, folder):
    props = {}
    rust, native = defaultdict(list), defaultdict(list)
    lines = check_output([args.exe.resolve(), case, folder], text=True).splitlines()
    for line in lines:
        task, *fields = line.split()
        if task.endswith(".step"):
            props[task] = list(map(float, fields))
        elif task == "faces":
            faces = int(fields[0])
        else:
            rust[task].append(int(fields[0]))
            if task == "mesh":
                rust["triangles"].append(int(fields[1]))
    native["build"] = measure_build(case, folder, props)
    raw = (folder / "result.step").read_bytes()
    expected = props["result.step"]
    part = load(raw)
    for i in range(6):
        start = perf_counter_ns()
        copy = load(raw)
        elapsed = perf_counter_ns() - start
        if verify(copy, expected) != faces:
            raise ValueError("unexpected face split")
        del copy
        mesh, count = checked_mesh(part, expected[0], args.parallel)
        if i:
            native["read"].append(elapsed)
            native["mesh"].append(mesh)
            native["triangles"].append(count)
    for task in ("build", "read", "mesh"):
        detail = "—"
        if task == "mesh":
            detail = f"{median(rust['triangles'])}/{median(native['triangles'])}"
        print(f"| {case} | {faces} | {task} | {stats(rust[task])} | "
              f"{stats(native[task])} | {detail} |", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("cases", nargs="*", default=["bracket", "housing", "vented", "adapter", "heatsink", "molded", "cover", "grille", "vacuum", "clevis", "coupling", "manifold", "impeller", "pins"])
    parser.add_argument("--parallel", action="store_true")
    parser.add_argument("--memory", type=int, default=0, help="fresh processes per RSS sample")
    parser.add_argument("--worker", choices=["idle", "read", "mesh"], help=argparse.SUPPRESS)
    parser.add_argument("--folder", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.memory < 0:
        parser.error("memory sample count must be nonnegative")
    if args.worker:
        memory_worker(args.worker, args.folder, args.parallel)
        sys.exit()
    with TemporaryDirectory() as root:
        print("| Case | Faces | Task | OK ms | OCCT ms | Triangles OK/OCCT |")
        print("|---|---:|---|---:|---:|---:|")
        for index, case in enumerate(args.cases):
            folder = Path(root) / str(index)
            folder.mkdir()
            run(args, case, folder)
        if args.memory:
            print("\n| Case | Child | OK MiB | OCCT MiB |\n|---|---|---:|---:|")
            for index, case in enumerate(args.cases):
                memory(args, case, Path(root) / str(index))
