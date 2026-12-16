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

KINDS = ("general_line", "general_bore", "general_cavity", "general_vertex",
         "shell_sphere", "shell_torus", "shell_cone", "spline_fillet",
         "spatial_sweep", "spatial_ellipse")


def generate(seed, index):
    rng = random.Random(f"{seed}:{index}")
    w = 10 ** rng.uniform(0.5, 2.5)
    d = w * rng.uniform(0.3, 1)
    h = w * rng.uniform(1, 4)
    radius = w * rng.uniform(0.03, 0.2)
    x, y = [w * rng.uniform(-0.5, 0.5) for _ in range(2)]
    q = rng.uniform(0.3, 2.8)
    return [w, d, h, radius, x, y, q]


def check(exe, kind, params):
    try:
        run = subprocess.run([exe, kind, *map(str, params)], capture_output=True,
                             text=True, timeout=30)
        if run.returncode:
            return {"openkernel": run.stderr[-2000:]}
        values = list(map(float, run.stdout.split()))
        if len(values) != 5 or not all(math.isfinite(v) for v in values):
            return {"openkernel": "missing finite mass properties"}
        return {}
    except (subprocess.TimeoutExpired, ValueError) as exc:
        return {"openkernel": str(exc)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--count", type=int, default=64, help="cases per family")
    parser.add_argument("--exchange-stride", type=int, default=16, help="0 disables OCCT")
    parser.add_argument("--output", type=Path, required=True)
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
        for kind in KINDS:
            misses = 0
            geometry_misses = 0
            exchanges = 0
            exchange_misses = 0
            for index in range(args.count):
                params = generate(args.seed, index)
                errors = check(exe, kind, params)
                exchanged = None
                if not errors and not kind.startswith("general_") and args.exchange_stride and index % args.exchange_stride == 0:
                    exchanged = exchange(exe, kind, params, args.seed + index)
                    exchanges += 1
                    exchange_misses += bool(exchanged)
                geometry_misses += bool(errors)
                row = dict(seed=args.seed, index=index, kind=kind, args=params,
                           errors=errors, exchange=exchanged, xt=not bool(errors),
                           step_supported=not kind.startswith("general_"))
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
