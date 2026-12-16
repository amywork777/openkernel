#!/usr/bin/env python3
"""Offline sweep, loft, pattern and curved Boolean fuzz controls.

Build the shape_fuzz Rust example and use the local OCP environment for
STEP assembly reimport. All input and failure rows are cached; no network
calls are made. Geometry and exchange outcomes are reported separately.
"""
import argparse
import json
import math
from pathlib import Path
import random
import subprocess

KINDS = ("draft_loft", "spline_loft", "twisted_loft", "arc_sweep",
         "spline_sweep", "sphere_pattern", "curved_cut", "torus_slice",
         "draft_block", "draft_round", "draft_bore")


def generate(seed, index):
    rng = random.Random(f"{seed}:{index}")
    w = 10 ** rng.uniform(0.5, 2.5)
    d = w * rng.uniform(0.3, 1)
    h = w * rng.uniform(1, 4)
    radius = w * rng.uniform(0.03, 0.2)
    x, y = [w * rng.uniform(-0.5, 0.5) for _ in range(2)]
    q = rng.uniform(0.3, 2.8)
    return [w, d, h, radius, x, y, q]


def twisted_area(params, n=128):
    """Independent trig parameterisation; tensor quadrature requires NumPy."""
    import numpy as np
    w, d, h, r, x, y, angle = params
    w, d, h, r, x, y = [v * 0.001 for v in (w, d, h, r, x, y)]
    ratio = 0.5 + r / w
    abscissa, weights = np.polynomial.legendre.leggauss(n)
    theta, t = (abscissa + 1) * math.pi, (abscissa + 1) * 0.5
    low = np.stack([w * np.cos(theta), d * np.sin(theta), np.zeros(n)], axis=-1)
    derivative = np.stack([-w * np.sin(theta), d * np.cos(theta), np.zeros(n)], axis=-1)
    rotation = np.array([[math.cos(angle), -math.sin(angle), 0],
                         [math.sin(angle), math.cos(angle), 0], [0, 0, 1]])
    high = low @ rotation.T * ratio + np.array([x, y, h])
    upper = derivative @ rotation.T * ratio
    du = derivative[None, :, :] * (1 - t[:, None, None]) + upper[None, :, :] * t[:, None, None]
    density = np.linalg.norm(np.cross(du, (high - low)[None, :, :]), axis=-1)
    wall = (density * weights[:, None] * weights[None, :]).sum() * math.pi * 0.5
    return wall + math.pi * w * d * (1 + ratio * ratio)


def check(exe, kind, params):
    try:
        run = subprocess.run([exe, kind, *map(str, params)], capture_output=True,
                             text=True, timeout=30)
        if run.returncode:
            return {"openkernel": run.stderr[-2000:]}
        values = list(map(float, run.stdout.split()))
        if len(values) != 5 or not all(math.isfinite(v) for v in values):
            return {"openkernel": "missing finite mass properties"}
        if kind == "twisted_loft":
            expected = twisted_area(params)
            if abs(values[1] / expected - 1) > 1e-7:
                return {"area": {"kernel": values[1], "independent": expected}}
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
                if not errors and args.exchange_stride and index % args.exchange_stride == 0:
                    exchanged = exchange(exe, kind, params, args.seed + index)
                    exchanges += 1
                    exchange_misses += bool(exchanged)
                geometry_misses += bool(errors)
                row = dict(seed=args.seed, index=index, kind=kind, args=params,
                           errors=errors, exchange=exchanged)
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
