"""Offline parity scores with a frozen native-only measurement calibration."""

import argparse
import csv
from dataclasses import dataclass
import json
import math
from pathlib import Path
import parity
import precision
import sections

# All four complete sweeps from before the calibration experiment.
TRAIN = frozenset((271828, 1618033, 8675309, 11235813))
FRESH = Path(__file__).with_name("noise-holdout.jsonl")
QUANTILE = 0.99


def read(path):
    for line in path.read_text().splitlines():
        yield json.loads(line)


def identity(row):
    return row[4], tuple(row[5])


def distinct(rows):
    seen = set()
    for row in rows:
        key = identity(row)
        if key not in seen:
            yield row
            seen.add(key)


@dataclass(frozen=True)
class Thresholds:
    volume: float = 1e-7
    area: float = 1e-7
    centroid: float = 1e-8


def drift(a, b):
    if (
        len(a) != 7
        or len(b) != 7
        or not all(map(math.isfinite, [*a, *b]))
        or min(*a[:4], *b[:4]) <= 0
    ):
        raise ValueError("invalid measurements")

    def relative(x, y):
        return abs(x - y) / max(x, y)

    return relative(a[2], b[2]), relative(a[3], b[3]), math.dist(a[4:], b[4:])


def calibrate(pairs):
    """One upper order statistic per observable, before applying strict floors."""
    errors = []
    for ref, moved in pairs:
        if ref[:2] != moved[:2]:
            raise ValueError("transformation changed counts")
        errors.append(drift(ref, moved))
    rank = math.ceil((len(errors) + 1) * QUANTILE)
    if rank > len(errors):
        raise ValueError("insufficient calibration pairs")
    raw = Thresholds(*(sorted(values)[rank - 1] for values in zip(*errors)))
    floor = Thresholds()
    limits = Thresholds(
        max(floor.volume, raw.volume), max(floor.area, raw.area), max(floor.centroid, raw.centroid)
    )
    return limits, raw


def frozen():
    train = list(distinct(row for row in read(precision.CACHE) if row[1] in TRAIN))
    if len(train) != 524:
        raise ValueError("calibration archive changed")
    return calibrate((row[6], row[-1]) for row in train)


def checks(a, b, limits):
    _, _, distance = drift(a, b)
    return (
        a[:2] == b[:2],
        math.isclose(a[2], b[2], rel_tol=limits.volume, abs_tol=1e-13),
        math.isclose(a[3], b[3], rel_tol=limits.area, abs_tol=1e-13),
        distance <= limits.centroid,
    )


def score(row, limits, exe=None):
    (
        suite,
        seed,
        stress,
        index,
        kind,
        args,
        native,
        exact,
        local,
        n,
        forward,
        m,
        reverse,
        alt,
        moved,
    ) = row
    if exe:
        exact = parity.run(exe, kind, args, "exact")
        current = parity.run(exe, kind, args, "parasolid-compat")
        # Even identical mass properties can hide moved edges.
        # Only the frozen snapshot has verified two-way distances.
        forward = reverse = None
        local = current
    out = dict(suite=suite, seed=seed, stress=stress, index=index, kind=kind)
    for mode, body in (("exact_", exact), ("", local)):
        for label, t in (("strict", Thresholds()), ("calibrated", limits)):
            tests = checks(native, body, t)
            out[mode + label] = int(all(tests))
            if not mode:
                out.update(
                    zip(
                        (
                            label + "_" + metric
                            for metric in ("counts", "volume", "area", "centroid")
                        ),
                        map(int, tests),
                    )
                )
    out.update(zip(("dv_rel", "da_rel", "dc_m"), drift(native, local)))
    out.update(
        local_to_native_m=forward,
        native_to_local_m=reverse,
        boundary=None if forward is None or reverse is None else int(max(forward, reverse) <= 1e-8),
    )
    out["native_self_strict"] = int(all(checks(native, moved, Thresholds()))) if moved else None
    out["native_self_calibrated"] = int(all(checks(native, moved, limits))) if moved else None
    out["strict_diagnosis"] = precision.classify(
        native, local, forward, reverse, sections.properties(kind, args)
    )
    return out


def report(rows):
    print(
        "Suite N exact-strict exact-calibrated strict calibrated counts volume area centroid boundary-checked boundary-misses"
    )
    for suite in [*sorted(set(row["suite"] for row in rows)), "total"]:
        group = [r for r in rows if suite == "total" or r["suite"] == suite]
        print(
            suite,
            len(group),
            *[
                sum(r[k] for r in group)
                for k in (
                    "exact_strict",
                    "exact_calibrated",
                    "strict",
                    "calibrated",
                    "calibrated_counts",
                    "calibrated_volume",
                    "calibrated_area",
                    "calibrated_centroid",
                )
            ],
            sum(r["boundary"] is not None for r in group),
            sum(r["boundary"] == 0 for r in group),
        )


def validate_fresh(rows, *, include_holdout=False):
    prior = {identity(row) for row in read(precision.CACHE)}
    if include_holdout:
        prior.update(identity(row) for row in read(FRESH))
    if not rows or any(identity(row) in prior for row in rows):
        raise ValueError("missing or previously seen input")
    if len(list(distinct(rows))) != len(rows):
        raise ValueError("duplicate input")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--csv", type=Path)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument("--input", type=Path, default=FRESH)
    sources.add_argument(
        "--history",
        choices=("main", "training", "holdout", "disputed"),
        help="Replay a historical population separately from the fresh holdout",
    )
    args = parser.parse_args()
    limits, raw = frozen()
    print("Native drift", raw)
    print("Floored limits", limits)
    if args.history:
        data = []
        for row in read(precision.CACHE):
            population = (
                row[0]
                if row[0] in ("disputed", "holdout")
                else ("training" if row[1] in TRAIN else "main")
            )
            if population == args.history:
                data.append(row)
        if args.history == "training":
            data = list(distinct(data))
    else:
        data = list(read(args.input))
        validate_fresh(data, include_holdout=args.input.resolve() != FRESH.resolve())
    rows = [score(r, limits, args.exe) for r in data]
    report(rows)
    pairs = [r for r in rows if r["native_self_strict"] is not None]
    if pairs:
        print(
            "Native self-comparison N strict calibrated",
            len(pairs),
            sum(r["native_self_strict"] for r in pairs),
            sum(r["native_self_calibrated"] for r in pairs),
        )
    if args.csv:
        with args.csv.open("w", newline="") as f:
            writer = csv.DictWriter(f, rows[0], lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
