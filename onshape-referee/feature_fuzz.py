#!/usr/bin/env python3
"""Offline composed-feature controls; no network calls or native holdouts.

Build the feature_fuzz Rust example, then run with the local OCP environment.
The executable checks analytic volume where available, topology, and meshes.
The optional exchange stride reimports emitted STEP assemblies through OCCT.
Every result, including failures, is flushed to the requested JSONL cache.
"""
import argparse
import json
import math
from pathlib import Path
import random
import subprocess

KINDS = ("rounded_shell", "rounded_tray", "drilled_shell", "rimmed_cup")


def generate(seed, index):
    """Independent per-index stream; dimensions in mm, final pose in radians."""
    rng = random.Random(f"{seed}:{index}")
    size = 10 ** rng.uniform(0, 3)
    w, d, h = [size * rng.uniform(0.5, 2) for _ in range(3)]
    radius = min(w, d, h) * rng.uniform(0.03, 0.4)
    bore = min(w, d) * rng.uniform(0.02, 0.15)
    # Keep the cavity bore clear of its planar side walls. Crossing this
    # bound would require a topology-changing offset, outside this sweep.
    limit = min(radius, (min(w, d) / 2 - bore) / 2)
    wall = limit * 10 ** rng.uniform(-2, -0.04)
    return [w, d, h, radius, wall, bore, rng.uniform(-math.pi, math.pi)]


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
    parser.add_argument("--exchange-stride", type=int, default=4, help="0 disables OCCT")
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
            for index in range(args.count):
                params = generate(args.seed, index)
                errors = check(exe, kind, params)
                exchanged = None
                if not errors and args.exchange_stride and index % args.exchange_stride == 0:
                    exchanged = exchange(exe, kind, params, args.seed + index)
                row = dict(seed=args.seed, index=index, kind=kind, args=params,
                           errors=errors, exchange=exchanged)
                print(json.dumps(row), file=out, flush=True)
                if errors or exchanged:
                    misses += 1
                    print(json.dumps(row), flush=True)
            failed += misses
            print(f"{kind}: {args.count - misses}/{args.count} passed", flush=True)
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
