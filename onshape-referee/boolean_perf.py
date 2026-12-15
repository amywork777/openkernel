"""Compare checked Booleans and cold meshing on shared synthetic STEP files."""
import argparse
from math import isclose
from pathlib import Path
from subprocess import check_output
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import occt
from exchange_perf import cold_mesh, load, stats


def verify(shape, expected):
    valid, values = occt.measure(shape)
    if not valid or len(expected) != 5 or not all(
        isclose(a, b, rel_tol=1e-8, abs_tol=1e-8) for a, b in zip(values[3:8], expected)
    ):
        raise ValueError((valid, values, expected))
    return values[0]


def run(exe, case, folder, parallel):
    lines = check_output([exe, case, folder], text=True).splitlines()
    samples = {"boolean": [], "mesh": []}
    triangles = set()
    shapes = {}
    for line in lines:
        key, *data = line.split()
        if key.endswith(".step"):
            shape = load((folder / key).read_bytes())
            props = list(map(float, data))
            faces = verify(shape, props)
            shapes[key] = shape
            if key == "result.step":
                expected = props
                native_faces = faces
        elif key == "faces":
            rust_faces = int(data[0])
        else:
            samples[key].append(int(data[0]))
            if key == "mesh":
                triangles.add(int(data[1]))

    op = {"union": occt.BRepAlgoAPI_Fuse, "lens": occt.BRepAlgoAPI_Common}.get(
        case, occt.BRepAlgoAPI_Cut
    )
    a, b = shapes["a.step"], shapes["b.step"]
    times = []
    for i in range(6):
        start = perf_counter_ns()
        builder = op(a, b)
        result = builder.Shape()
        elapsed = perf_counter_ns() - start
        if not builder.IsDone():
            raise ValueError(f"{case} failed")
        verify(result, expected)
        del result, builder
        if i:
            times.append(elapsed)

    # Both meshers read the identical result fixture, including its face splits.
    meshes = []
    counts = set()
    body = shapes["result.step"]
    for i in range(6):
        elapsed, count = cold_mesh(body, parallel)
        props = occt.GProp_GProps()
        occt.BRepGProp.VolumeProperties_s(body, props, True, False, True)
        if not isclose(props.Mass()*1e-9, expected[0], rel_tol=0.01):
            raise ValueError("mesh volume drift")
        if i:
            meshes.append(elapsed)
            counts.add(count)

    def span(numbers):
        return str(min(numbers)) if len(numbers) == 1 else f"{min(numbers)}–{max(numbers)}"

    print(f"| {case} | {rust_faces}/{native_faces} | {span(triangles)}/{span(counts)} | "
          f"{stats(samples['boolean'])} | {stats(times)} | {stats(samples['mesh'])} | "
          f"{stats(meshes)} |", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("cases", nargs="*", default=["union", "bore", "lens", "8", "16"])
    parser.add_argument("--parallel", action="store_true", help="enable OCCT parallel meshing")
    args = parser.parse_args()
    print("| Case | Faces OK/OCCT | Triangles OK/OCCT | OK Boolean ms | OCCT Boolean ms | "
          "OK mesh ms | OCCT mesh ms |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for name in args.cases:
        with TemporaryDirectory() as tmp:
            run(args.exe.resolve(), name, Path(tmp), args.parallel)
