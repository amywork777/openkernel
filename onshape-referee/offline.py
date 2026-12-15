"""Compare analytic integrals and optional compatibility readings on the same solids.
Uses cached numerical data only. No network requests or credential handling.
"""

import argparse
import csv
import math
from pathlib import Path
import subprocess
import noise
import noise_replay
import parity
import precision
import witness

POINTS = Path(__file__).with_name("offline-points.jsonl")


def population(group):
    if group == "recent":
        yield from noise.read(noise.FRESH)
    elif group == "targeted":
        for row, _, _, _ in noise_replay.cases():
            yield row
    elif group == "history":
        yield from noise.read(precision.CACHE)
    else:
        raise ValueError(group)


def measure(exe, kind, args):
    output = subprocess.check_output(
        [exe, kind, *map(str, args), "parasolid-compat", "estimate"], text=True, timeout=30
    )
    *values, count = map(float, output.split())
    if len(values) != 7 or not count.is_integer() or count < 0:
        raise ValueError("invalid estimate")
    return values, int(count)


def samples():
    points = {}
    for path in (POINTS, noise_replay.POINTS):
        for kind, args, pts in noise.read(path):
            key = kind, tuple(args)
            if (
                key in points
                or not pts
                or any(len(p) != 3 or not all(map(math.isfinite, p)) for p in pts)
            ):
                raise ValueError("invalid point set")
            points[key] = pts
    return points


def replay(exe, rows):
    limits, _ = noise.frozen()
    points = samples()
    for row in rows:
        suite, seed, stress, index, kind, args, native, _, old, *_ = row
        true = parity.run(exe, kind, args, "parasolid-compat")
        estimate, count = measure(exe, kind, args)
        if true[:2] != estimate[:2] or (count == 0 and estimate != true):
            raise ValueError("mismatched compatibility results")
        output = dict(suite=suite, seed=seed, stress=stress, index=index, kind=kind, spans=count)
        for mode, body in (("original", old), ("analytic", true), ("estimate", estimate)):
            for name, t in (("strict", noise.Thresholds()), ("calibrated", limits)):
                output[f"{mode}_{name}"] = int(all(noise.checks(native, body, t)))
            output.update(
                zip(
                    [mode + "_" + field for field in ("dv_rel", "da_rel", "dc_m")],
                    noise.drift(native, body),
                )
            )
        pts = points.get(noise.identity(row))
        output["counts"] = int(true[:2] == native[:2])
        output["reverse_m"] = None
        if pts:
            if len(pts) != row[11]:
                raise ValueError("wrong point count")
            output["reverse_m"] = witness.reverse(exe, dict(kind=kind, args=args), pts)
        yield output


def report(rows):
    print(
        "suite N original strict/calibrated analytic strict/calibrated estimate strict/calibrated counts reverse-checked reverse-misses"
    )
    for suite in [*sorted(set(r["suite"] for r in rows)), "total"]:
        subset = [r for r in rows if suite == "total" or r["suite"] == suite]
        reverse = [r["reverse_m"] for r in subset if r["reverse_m"] is not None]
        print(
            suite,
            len(subset),
            *[
                sum(r[m + "_" + t] for r in subset)
                for m in ("original", "analytic", "estimate")
                for t in ("strict", "calibrated")
            ],
            sum(r["counts"] for r in subset),
            len(reverse),
            sum(v > 1e-8 for v in reverse),
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--group", choices=("recent", "targeted", "history"), default="recent")
    parser.add_argument("--csv", type=Path)
    args = parser.parse_args()
    results = list(replay(args.exe, population(args.group)))
    report(results)
    if args.csv:
        with args.csv.open("w", newline="") as f:
            writer = csv.DictWriter(f, results[0], lineterminator="\n")
            writer.writeheader()
            writer.writerows(results)
