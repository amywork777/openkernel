"""Register local predictions, then score immutable first encounters offline."""

import argparse
import csv
from hashlib import sha256
import json
import math
from pathlib import Path

import noise
import noise_batch
import offline
import parity
import sections
import witness


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def cases(plan):
    for batch in plan["batches"]:
        yield from batch["rows"]


def validate(plan, previous=()):
    rows = list(cases(plan))
    if not rows or any(not batch["rows"] for batch in plan["batches"]):
        raise ValueError("empty trial or batch")
    noise.validate_fresh(rows, include_holdout=True)
    seen = {noise.identity(row) for old in previous for row in cases(old)}
    if any(noise.identity(row) in seen for row in rows):
        raise ValueError("previously registered input")
    if plan["limits"] != vars(noise.frozen()[0]):
        raise ValueError("threshold change")
    for row in rows:
        *_, exact, raw, estimate, count, n = row
        noise.drift(exact, raw)
        noise.drift(raw, estimate)
        if raw[:2] != estimate[:2] or (count == 0 and raw != estimate):
            raise ValueError("estimate changed geometry or unadjusted measurements")
        if not 1 <= n <= 16 or count < 0:
            raise ValueError("invalid sample or span count")


def register(exe, folder, seeds):
    batches = []
    folder.mkdir(exist_ok=True, parents=True)
    for seed in seeds:
        for script, group, samples in noise_batch.prepare(exe, folder, seed):
            key = digest(script)
            if (folder / (key + ".json")).exists():
                raise ValueError("reply already present")
            rows = []
            for r, probes in zip(group, samples, strict=True):
                kind, args = r["kind"], r["args"]
                readings = [parity.run(exe, kind, args, mode) for mode in parity.MODES]
                estimate, count = offline.measure(exe, kind, args)
                rows.append(
                    [
                        r["suite"],
                        seed,
                        int(r["stress"]),
                        r["index"],
                        kind,
                        args,
                        *readings,
                        estimate,
                        count,
                        len(probes),
                    ]
                )
            batches.append(dict(name=script.stem, sha256=key, rows=rows))
    return dict(binary=digest(exe), limits=vars(noise.frozen()[0]), batches=batches)


def verify_assets(exe, folder, plan):
    """Check every frozen artifact offline before spending an evaluation call."""
    validate(plan)
    problems = []
    for path, expected, label in [
        (exe, plan["binary"], "registered executable"),
        *[
            (folder / (batch["name"] + ".fs"), batch["sha256"], batch["name"])
            for batch in plan["batches"]
        ],
    ]:
        if not path.is_file():
            problems.append(f"{label}: missing")
        elif digest(path) != expected:
            problems.append(f"{label}: SHA-256 mismatch")
    if problems:
        raise ValueError("frozen trial is not ready: " + "; ".join(problems))


def capture(exe, folder, plan):
    verify_assets(exe, folder, plan)
    for batch in plan["batches"]:
        key = batch["sha256"]
        if digest(folder / (batch["name"] + ".fs")) != key:
            raise ValueError("script changed")
        result = json.loads((folder / (key + ".json")).read_text())["result"]
        values = [item["value"] for item in result["value"]]
        rows = batch["rows"]
        for row, data in zip(rows, witness.decode(values, len(rows)), strict=True):
            native, forward, points, alt, moved = data
            reverse = witness.reverse(exe, dict(kind=row[4], args=row[5]), points)
            yield [*row[:6], native, forward, reverse, alt, moved, points]


def compare(plan, observed):
    limits = noise.frozen()[0]
    for row, result in zip(cases(plan), observed, strict=True):
        if row[:6] != result[:6]:
            raise ValueError("response out of order")
        suite, seed, stress, index, kind, args, exact, raw, estimate, spans, n = row
        native, forward, reverse, alt, moved, pts = result[6:]
        if (
            not pts
            or len(alt) != 3
            or any(len(p) != 3 for p in pts)
            or not all(math.isfinite(v) for p in [*pts, alt] for v in p)
            or not all(math.isfinite(x) and x >= 0 for x in [forward, reverse])
        ):
            raise ValueError("invalid witnesses")
        out = dict(suite=suite, seed=seed, stress=stress, index=index, kind=kind, spans=spans)
        for mode, body in (
            ("exact", exact),
            ("analytic", raw),
            ("estimate", estimate),
            ("self", moved),
        ):
            for test, thresholds in (
                ("strict", noise.Thresholds()),
                ("calibrated", limits),
            ):
                out[mode + "_" + test] = int(all(noise.checks(native, body, thresholds)))
            out.update(
                zip(
                    [mode + "_" + k for k in ("dv_rel", "da_rel", "dc_m")],
                    noise.drift(native, body),
                )
            )
        out.update(
            counts=int(native[:2] == raw[:2]),
            n=n,
            forward=forward,
            m=len(pts),
            reverse=reverse,
            boundary=int(max(forward, reverse) <= 1e-8),
        )
        # Check any disagreement against independent shape integrals.
        # This diagnostic never contributes to either score.
        out.update(control_native=None, control_analytic=None)
        if not (out["analytic_strict"] and out["estimate_strict"]):
            expected = sections.properties(kind, args)
            if expected is not None:
                for key, reading in (("native", native), ("analytic", raw)):
                    out["control_" + key] = int(
                        all(noise.checks(reading, reading[:2] + expected, limits))
                    )
        yield out


def report(rows):
    fields = [k for k in rows[0] if k.endswith(("_strict", "_calibrated"))] + [
        "counts",
        "boundary",
    ]
    print("suite N", *fields)
    for suite in [*sorted({r["suite"] for r in rows}), "total"]:
        group = [r for r in rows if suite in ("total", r["suite"])]
        print(suite, len(group), *[sum(r[k] for r in group) for k in fields])
    for mode in ("analytic", "estimate"):
        key = mode + "_calibrated"
        print(
            mode,
            "calibrated only here",
            sum(r[key] and not r["self_calibrated"] for r in rows),
            "only native",
            sum(r["self_calibrated"] and not r[key] for r in rows),
            "passing with boundary miss",
            sum(r[key] and not r["boundary"] for r in rows),
        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("plan", type=Path)
    p.add_argument("--exe", type=Path)
    p.add_argument("--cache", type=Path)
    p.add_argument("--csv", type=Path)
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--register", type=int, nargs="+")
    mode.add_argument("--capture", type=Path)
    mode.add_argument("--score", type=Path)
    mode.add_argument(
        "--verify", action="store_true", help="check frozen assets offline before evaluation"
    )
    args = p.parse_args()
    if not args.score and not (args.cache and args.exe):
        p.error("supply --exe and --cache")
    if args.register:
        plan = register(args.exe, args.cache, args.register)
        prior = (
            json.loads(path.read_text()) for path in args.plan.parent.glob("trial-*.plan.json")
        )
        validate(plan, prior)
        with args.plan.open("x") as f:
            print(json.dumps(plan, separators=(",", ":"), allow_nan=False), file=f)
    else:
        plan = json.loads(args.plan.read_text())
        validate(plan)
        if args.verify:
            verify_assets(args.exe, args.cache, plan)
            print(
                f"Verified {len(plan['batches'])} scripts and the registered executable; "
                "no network calls"
            )
            raise SystemExit(0)
        if args.capture:
            observed = list(capture(args.exe, args.cache, plan))
        else:
            observed = list(noise.read(args.score))
        results = list(compare(plan, observed))
        if args.capture:
            with args.capture.open("x") as f:
                for obs in observed:
                    print(json.dumps(obs, separators=(",", ":"), allow_nan=False), file=f)
        report(results)
        if args.csv:
            with args.csv.open("w", newline="") as f:
                writer = csv.DictWriter(f, results[0], lineterminator="\n")
                writer.writeheader()
                writer.writerows(results)
