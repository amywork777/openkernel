#!/usr/bin/env python3
"""Offline draft/blend, pattern and tangent/coincident Boolean controls.

Build the contact_fuzz Rust example and use the local OCP environment for
STEP assembly reimport. All input and failure rows are cached; no network
calls are made. Geometry and exchange outcomes are reported separately.
"""
import argparse
import json
import math
from pathlib import Path
import random
import subprocess

KINDS = ("draft_fillet_round", "draft_fillet_block", "draft_rejoin", "pattern_pegs",
         "pattern_boxes", "tangent_cylinders", "tangent_spheres",
         "coincident_cylinder", "coincident_cone", "coincident_block",
         "pattern_duplicate", "pattern_ring")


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
            restrictions = 0
            for index in range(args.count):
                params = generate(args.seed, index)
                errors = check(exe, kind, params)
                exchanged = None
                if not errors and args.exchange_stride and index % args.exchange_stride == 0:
                    exchanged = exchange(exe, kind, params, args.seed + index)
                    exchanges += 1
                    exchange_misses += bool(exchanged)
                geometry_misses += bool(errors)
                restricted = kind == "tangent_cylinders" and int(params[6] * 10) % 3 == 1
                restrictions += restricted
                row = dict(seed=args.seed, index=index, kind=kind, args=params,
                           errors=errors, exchange=exchanged,
                           expected_restriction="nonmanifold line-contact union" if restricted else None)
                print(json.dumps(row), file=out, flush=True)
                if errors or exchanged:
                    misses += 1
                    print(json.dumps(row), flush=True)
            failed += misses
            print(f"{kind}: {args.count - geometry_misses}/{args.count} geometry; "
                  f"{exchanges - exchange_misses}/{exchanges} exchange; "
                  f"{restrictions} expected nonmanifold rejections", flush=True)
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
