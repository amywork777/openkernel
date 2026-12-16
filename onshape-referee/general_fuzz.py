#!/usr/bin/env python3
"""Offline general-volume, curved shell, spline blend and spatial sweep controls.

Build the general_fuzz Rust example and use the local OCP environment for
STEP assembly reimport. All input and failure rows are cached; no network
calls are made. Geometry and exchange outcomes are reported separately.
"""
import argparse
import json
import math
from pathlib import Path
import random
import subprocess
import time

KINDS = ("general_line", "general_bore", "general_cavity", "general_vertex",
         "shell_sphere", "shell_torus", "shell_cone", "spline_fillet",
         "spatial_sweep", "spatial_ellipse", "shell_spline", "shell_spline_open",
         "shell_spline_taper", "spline_fillet_rational", "spline_fillet_reverse",
         "spatial_helix", "spatial_helix_ellipse", "spline_fillet_cubic",
         "spline_fillet_cubic_rational", "spline_fillet_tapered", "spatial_partial",
         "spatial_reverse", "spatial_closed", "spatial_closed_ellipse", "spatial_closed_lobed",
         "loft_eccentric", "loft_lobed", "loft_reversed", "spatial_rational",
         "spatial_inflection", "spatial_inflection_ellipse", "spatial_helix_reverse",
         "shell_spline_tube", "shell_spline_taper_open", "slotted_sleeve")


def generate(seed, index):
    rng = random.Random(f"{seed}:{index}")
    w = 10 ** rng.uniform(0.5, 2.5)
    d = w * rng.uniform(0.3, 1)
    h = w * rng.uniform(1, 4)
    radius = w * rng.uniform(0.03, 0.2)
    x, y = [w * rng.uniform(-0.5, 0.5) for _ in range(2)]
    q = rng.uniform(0.3, 2.8)
    return [w, d, h, radius, x, y, q]


def check(exe, kind, params, timings=None):
    start = time.perf_counter()
    try:
        run = subprocess.run([exe, kind, *map(str, params)], capture_output=True,
                             text=True, timeout=30)
        if timings is not None:
            timings["elapsed_s"] = time.perf_counter() - start
            for line in run.stderr.splitlines():
                fields = line.split()
                if len(fields) == 3 and fields[0] == "phase":
                    timings[fields[1]] = float(fields[2])
        if run.returncode:
            return {"openkernel": run.stderr[-2000:]}
        values = list(map(float, run.stdout.split()))
        if len(values) != 5 or not all(math.isfinite(v) for v in values):
            return {"openkernel": "missing finite mass properties"}
        return {}
    except subprocess.TimeoutExpired as exc:
        if timings is not None:
            timings["elapsed_s"] = time.perf_counter() - start
        stderr = exc.stderr or b""
        if isinstance(stderr, bytes):
            stderr = stderr.decode(errors="replace")
        return {"openkernel": str(exc), "partial_stderr": stderr[-2000:]}
    except ValueError as exc:
        return {"openkernel": str(exc)}


def boundary_exchange(exe, kind, params, seed):
    """Compare a non-manifold STEP boundary's faces and surface mass in OCCT."""
    import occt as o
    from OCP.TopExp import TopExp_Explorer
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    try:
        run = subprocess.run([exe, kind, *map(str, params), "boundary", str(seed)],
                             capture_output=True, timeout=20)
        if run.returncode:
            return {"openkernel": run.stderr[-1500:].decode(errors="replace")}
        header, marker, data = run.stdout.partition(b"ISO-10303-21;")
        count, area, *centre = map(float, header.split())
        if not marker or len(centre) != 3:
            return {"openkernel": "missing boundary metadata"}
        shape = o.read_step(marker + data)
        if o.entities(shape, o.TopAbs_SOLID).Extent() != 0:
            return {"occt": "boundary import unexpectedly made solids"}
        if o.entities(shape, o.TopAbs_FACE).Extent() != count:
            return {"occt": "face count mismatch"}
        faces = TopExp_Explorer(shape, o.TopAbs_FACE)
        while faces.More():
            if not o.BRepCheck_Analyzer(faces.Current()).IsValid():
                return {"occt": "invalid imported face"}
            faces.Next()
        mass = GProp_GProps()
        BRepGProp.SurfaceProperties_s(shape, mass, 1e-11)
        p = mass.CentreOfMass()
        if not math.isclose(mass.Mass()*1e-6, area, rel_tol=1e-7, abs_tol=1e-13) or math.dist([p.X()*1e-3,p.Y()*1e-3,p.Z()*1e-3],centre) > 1e-8:
            return {"occt": {"surface_mass": [mass.Mass()*1e-6, p.X()*1e-3, p.Y()*1e-3, p.Z()*1e-3],
                             "expected": [area, *centre]}}
        return {}
    except (ValueError, subprocess.TimeoutExpired) as exc:
        return {"boundary": str(exc)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--count", type=int, default=64, help="cases per family")
    parser.add_argument("--exchange-stride", type=int, default=16, help="0 disables OCCT")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--kinds", nargs="+", choices=KINDS, default=KINDS)
    args = parser.parse_args()
    if args.count <= 0 or args.exchange_stride < 0:
        parser.error("count must be positive and exchange stride nonnegative")
    if args.exchange_stride:
        from part_fuzz import exchange
    exe = args.exe.resolve()
    failed = 0
    args.output.parent.mkdir(parents=True, exist_ok=True)
    # Never silently overwrite a previous experiment.
    with args.output.open("x") as out:
        for kind in args.kinds:
            misses = 0
            geometry_misses = 0
            exchanges = 0
            exchange_misses = 0
            for index in range(args.count):
                params = generate(args.seed, index)
                timings = {}
                errors = check(exe, kind, params, timings)
                exchanged = None
                if not errors and args.exchange_stride and index % args.exchange_stride == 0:
                    started = time.perf_counter()
                    exchanged = (boundary_exchange if kind.startswith("general_") else exchange)(exe, kind, params, args.seed + index)
                    timings["exchange_elapsed_s"] = time.perf_counter() - started
                    exchanges += 1
                    exchange_misses += bool(exchanged)
                geometry_misses += bool(errors)
                row = dict(seed=args.seed, index=index, kind=kind, args=params,
                           errors=errors, exchange=exchanged, timings=timings, xt=not bool(errors),
                           step_supported=True, step_boundary=kind.startswith("general_"))
                print(json.dumps(row), file=out, flush=True)
                if errors or exchanged:
                    misses += 1
                    print(json.dumps(row), flush=True)
            failed += misses
            print(f"{kind}: {args.count - geometry_misses}/{args.count} geometry; "
                  f"{exchanges - exchange_misses}/{exchanges} exchange", flush=True)
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
