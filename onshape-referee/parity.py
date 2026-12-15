"""Replay the cached synthetic Onshape measurements locally. Never sends requests."""

import argparse
import csv
import json
import math
from pathlib import Path
import subprocess

CACHE = Path(__file__).with_name("parity-2026-12-15.jsonl")
MODES = ("exact", "parasolid-compat")
FIELDS = ("solids", "faces", "volume_m3", "area_m2", "cx_m", "cy_m", "cz_m")


def run(exe, kind, args, mode):
    proc = subprocess.run(
        [exe, kind, *map(str, args), mode], capture_output=True, timeout=30, check=True, text=True
    )
    values = list(map(float, proc.stdout.split()))
    if len(values) != len(FIELDS) or not all(map(math.isfinite, values)):
        raise ValueError("malformed local measurement")
    return values


def scores(a, b):
    same = a[0] == b[0]
    topology = same and a[1] == b[1]
    mass = same and all(
        math.isclose(u, v, rel_tol=1e-7, abs_tol=1e-13) for u, v in zip(a[2:4], b[2:4])
    )
    centre = math.dist(a[4:], b[4:]) <= 1e-8
    return (same, topology, mass, mass and centre, topology and mass and centre)


def replay(exe, out):
    rows = []
    for line in CACHE.read_text().splitlines():
        suite, seed, stress, index, kind, args, native = json.loads(line)
        row = dict(suite=suite, seed=seed, stress=stress, index=index, kind=kind)
        row.update(zip(("native_" + field for field in FIELDS), native))
        for mode in MODES:
            try:
                result = run(exe, kind, args, mode)
            except (ValueError, subprocess.SubprocessError) as exc:
                print("failed", suite, seed, stress, index, kind, mode, type(exc).__name__)
                result = []
            tests = scores(native, result) if result else (False,) * 5
            row.update(zip((mode + "_" + field for field in FIELDS), result or [""] * 7))
            row.update(
                zip(
                    (
                        mode + "_" + test
                        for test in ("count", "faces_match", "mass", "centre", "all")
                    ),
                    map(int, tests),
                )
            )
        rows.append(row)
    with out.open("w", newline="") as handle:
        writer = csv.DictWriter(handle, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    return rows


def table(rows, by_kind=False):
    """One row per suite or per generator, with distinct populations kept apart."""
    columns = [
        ("exact", "all"),
        ("parasolid-compat", "all"),
        ("exact", "mass"),
        ("parasolid-compat", "mass"),
        ("parasolid-compat", "faces_match"),
    ]
    print(
        "| Suite | Family | N | Exact all | Compat all | Exact V+A | Compat V+A | Compat counts |"
    )
    print("|---|---|---:|---:|---:|---:|---:|---:|")
    for suite in sorted(set(row["suite"] for row in rows)):
        group = [row for row in rows if row["suite"] == suite]
        kinds = sorted(set(row["kind"] for row in group)) if by_kind else ["All"]
        for kind in kinds:
            sample = [r for r in group if kind == "All" or r["kind"] == kind]
            cells = [suite, kind, str(len(sample))]
            for mode, test in columns:
                n = sum(int(r[mode + "_" + test]) for r in sample)
                cells.append(f"{n} ({n / len(sample):.1%})")
            print("| " + " | ".join(cells) + " |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--families", action="store_true")
    args = parser.parse_args()
    rows = replay(args.exe, args.output)
    table(rows, args.families)
    if any(r[m + "_solids"] == "" for m in MODES for r in rows):
        raise SystemExit("incomplete replay")
