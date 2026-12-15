"""Replay the previous boundary and unresolved misses on identical native edge points."""

import argparse
import csv
from pathlib import Path

import noise
import parity
import precision
import witness

DETAIL = Path(__file__).with_name("noise-detail.jsonl")


POINTS = Path(__file__).with_name("noise-points.jsonl")


def cases():
    previous = {(kind, tuple(args)): pts for kind, args, pts in noise.read(POINTS)}
    missed = {}
    for row in noise.read(precision.CACHE):
        if row[1] not in noise.TRAIN:
            continue
        control = precision.sections.properties(row[4], row[5])
        diagnosis = precision.classify(row[6], row[8], row[10], row[12], control)
        if diagnosis in ("boundary", "unresolved"):
            missed[noise.identity(row)] = row, diagnosis
    for seed, kind, args, native, faces, edges in noise.read(DETAIL):
        if kind == "breakout":  # Through-drill controls
            continue
        row, diagnosis = missed.pop((kind, tuple(args)))
        if seed != row[1] or not all(precision.checks(row[6], native)) or len(faces) != native[1]:
            raise ValueError("inconsistent native repeat")
        if not edges or any(len(e) != 16 for e in edges):
            raise ValueError("incomplete edge data")
        points = [[v * 0.001 for v in e[j : j + 3]] for e in edges for j in range(1, 16, 3)]
        original = previous.pop(noise.identity(row))
        if len(original) != row[11]:
            raise ValueError("inconsistent vertex and edge sample count")
        yield row, diagnosis, original, points
    if missed or previous:
        raise ValueError("missing case")


def replay(before, after):
    limits, _ = noise.frozen()
    for row, diagnosis, original, points in cases():
        _, seed, _, _, kind, args, native, *_ = row
        output = dict(
            seed=seed,
            kind=kind,
            previous=diagnosis,
            original_points=len(original),
            new_edge_points=len(points),
        )
        for label, exe in [("before_", before), ("after_", after)]:
            local = parity.run(exe, kind, args, "parasolid-compat")
            output[label + "original_reverse_m"] = witness.reverse(
                exe, dict(kind=kind, args=args), original
            )
            output[label + "new_edges_m"] = witness.reverse(exe, dict(kind=kind, args=args), points)
            output.update(
                zip(
                    [label + field for field in ("dv_rel", "da_rel", "dc_m")],
                    noise.drift(native, local),
                )
            )
            output[label + "strict"] = int(all(noise.checks(native, local, noise.Thresholds())))
            output[label + "calibrated"] = int(all(noise.checks(native, local, limits)))
        yield output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("before", "after", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    rows = list(replay(args.before, args.after))
    with args.output.open("w", newline="") as f:
        writer = csv.DictWriter(f, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
