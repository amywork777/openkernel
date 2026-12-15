"""Score frozen first encounters and optionally replay the current local binary offline."""

import argparse
import csv
from hashlib import sha256
import json
import math
from pathlib import Path

import parity
import sections

CACHE = Path(__file__).with_name("precision-2026-12-15.jsonl")
ROUNDS = {271828: "A", 1618033: "B", 8675309: "C", 11235813: "C"}
FIELDS = ("counts", "volume", "area", "centroid", "all")


def checks(native, local):
    _, counts, _, _, full = parity.scores(native, local)
    return (
        counts,
        *(math.isclose(a, b, rel_tol=1e-7, abs_tol=1e-13) for a, b in zip(native[2:4], local[2:4])),
        math.dist(native[4:], local[4:]) <= 1e-8,
        full,
    )


def classify(native, local, forward, reverse, control):
    flags = checks(native, local)
    if flags[-1]:
        if forward is not None and reverse is not None and max(forward, reverse) > 1e-8:
            return "pass_with_boundary_difference"
        return "pass"
    if not flags[0]:
        return "counts"
    if forward is None or reverse is None:
        return "unresolved"
    if max(forward, reverse) > 1e-8:
        return "boundary"
    if (
        control is not None
        and checks(local, local[:2] + control)[-1]
        and not checks(native, native[:2] + control)[-1]
    ):
        return "measurement"
    return "unresolved"


def results(exe=None):
    for line in CACHE.read_text().splitlines():
        suite, seed, stress, index, kind, args, native, exact, local, n, fwd, m, rev, alt, moved = (
            json.loads(line)
        )
        group = suite if suite in ("holdout", "disputed") else ROUNDS.get(seed, "main")
        row = dict(group=group, suite=suite, seed=seed, stress=stress, index=index, kind=kind)
        # Ordinary and stress runs can generate identical tangent inputs.
        # Compare full-precision operation + arguments, ignoring run labels.
        row["input_id"] = sha256(
            json.dumps([kind, args], separators=(",", ":")).encode()
        ).hexdigest()
        if exe is not None:
            exact = parity.run(exe, kind, args, "exact")
            current = parity.run(exe, kind, args, "parasolid-compat")
            # Body samples in this archive refer to the frozen binary.
            # Replaying aggregate measures does not refresh the witnesses.
            if current != local:
                n = fwd = m = rev = None
            local = current
        control = sections.properties(kind, args)
        row.update(zip(("exact_" + k for k in FIELDS), map(int, checks(native, exact))))
        row.update(zip(FIELDS, map(int, checks(native, local))))
        row.update(
            dv_rel=local[2] / native[2] - 1,
            da_rel=local[3] / native[3] - 1,
            dc_m=math.dist(local[4:], native[4:]),
            local_samples=n,
            local_to_native_m=fwd,
            native_samples=m,
            native_to_local_m=rev,
            pose_dv_rel=moved[2] / native[2] - 1 if moved else None,
            pose_da_rel=moved[3] / native[3] - 1 if moved else None,
            pose_dc_m=math.dist(native[4:], moved[4:]) if moved else None,
            alt_dc_m=math.dist(native[4:], alt) if alt else None,
            control_dv_rel=local[2] / control[0] - 1 if control else None,
            control_da_rel=local[3] / control[1] - 1 if control else None,
            control_dc_m=math.dist(local[4:], control[2:]) if control else None,
            diagnosis=classify(native, local, fwd, rev, control),
        )
        yield row


def summary(rows):
    counts = [
        sum(r[name] for r in rows)
        for name in ("exact_all", "all", "counts", "volume", "area", "centroid")
    ]
    return [
        len(rows),
        *counts,
        *[
            sum(r["diagnosis"] == label for r in rows)
            for label in (
                "measurement",
                "boundary",
                "unresolved",
                "counts",
                "pass_with_boundary_difference",
            )
        ],
    ]


def report(rows):
    print(
        "Population / N / exact / compat / counts / V / A / C / measurement / boundary / unresolved / count misses / passing with boundary difference"
    )
    for name, groups in [
        ("main", ["main"]),
        ("fresh", ROUNDS.values()),
        ("A", ["A"]),
        ("B", ["B"]),
        ("C", ["C"]),
        ("old", ["holdout"]),
        ("disputed", ["disputed"]),
    ]:
        subset = [r for r in rows if r["group"] in groups]
        print(name, *summary(subset))
        if name in ("main", "fresh"):
            distinct = {r["input_id"]: r for r in subset}
            print("  distinct", *summary(list(distinct.values())))
            for suite in sorted({r["suite"] for r in subset}):
                print(" ", suite, *summary([r for r in subset if r["suite"] == suite]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--csv", type=Path)
    args = parser.parse_args()
    rows = list(results(args.exe))
    if args.csv:
        with args.csv.open("w", newline="") as file:
            writer = csv.DictWriter(file, rows[0], lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    report(rows)
