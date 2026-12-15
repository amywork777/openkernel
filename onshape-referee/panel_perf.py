"""Compare panel meshes against the same rational surface in millimetres."""
import argparse
from pathlib import Path
from subprocess import check_output
from tempfile import TemporaryDirectory

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.GeomAbs import GeomAbs_BSplineSurface
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS

import occt
from exchange_perf import cold_mesh, load, stats


def export_roof(body, path):
    faces = occt.entities(body, occt.TopAbs_FACE)
    roofs = []
    for i in range(1, faces.Extent() + 1):
        face = TopoDS.Face(faces.FindKey(i))
        if BRepAdaptor_Surface(face).GetType() == GeomAbs_BSplineSurface:
            roofs.append(face)
    roof, = roofs
    loc = TopLoc_Location()
    tri = BRep_Tool.Triangulation_s(roof, loc)
    transform = loc.Transformation()
    with path.open("w") as out:
        for i in range(1, tri.NbTriangles() + 1):
            ids = tri.Triangle(i).Get()
            print(*(x for j in ids for x in tri.Node(j).Transformed(transform).Coord()), file=out)
    return tri.NbTriangles()


def run(exe, n, chord, folder, parallel):
    file = folder / "roof.step"
    args = [exe, file, str(n), str(chord)]
    lines = check_output(args, text=True).splitlines()
    body = load(file.read_bytes())
    if not occt.measure(body)[0]:
        raise ValueError("invalid panel")
    times = []
    totals = set()
    for i in range(6):
        elapsed, total = cold_mesh(body, parallel, chord)
        if i:
            times.append(elapsed)
            totals.add(total)
    dump = folder / "triangles.txt"
    roof = export_roof(body, dump)
    error = check_output(args + [dump], text=True)
    for name, counts, samples, report in (
        ("OK", {int(line.split()[1]) for line in lines[:-1]},
         [int(line.split()[2]) for line in lines[:-1]], lines[-1]),
        ("OCCT", totals, times, error),
    ):
        _, curved, gap, angle = report.split()
        if name == "OCCT" and int(curved) != roof:
            raise ValueError("incomplete roof")
        if name == "OK" and not (float(gap) <= chord and float(angle) <= 0.2):
            raise ValueError(f"panel exceeded tolerance at {n} spans and {chord} mm")
        total = str(min(counts)) if len(counts) == 1 else f"{min(counts)}–{max(counts)}"
        print(f"| {n} | {chord} | {name} | {total} | {curved} | "
              f"{float(gap):.6f} | {float(angle):.5f} | {stats(samples)} |", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("grids", nargs="*", default=["16", "48", "crop-16", "window-48"])
    parser.add_argument("--chord", nargs="+", type=float, default=[0.5, 0.25])
    parser.add_argument("--parallel", action="store_true")
    args = parser.parse_args()
    print("| Layout and spans | Request mm | Kernel | Total | Roof | Gap mm | Turn rad | Mesh ms |")
    print("|---:|---:|---|---:|---:|---:|---:|---:|")
    with TemporaryDirectory() as folder:
        for n in args.grids:
            for chord in args.chord:
                run(args.exe.resolve(), n, chord, Path(folder), args.parallel)
