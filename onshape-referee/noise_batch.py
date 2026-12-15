"""Prepare or replay compact synthetic holdout batches, without network access."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import noise
import parity
import witness

SEEDS = (32452843, 49979687)


def inputs(seed):
    import families

    seen = set()
    rows = []
    for group in families.GROUPS:
        for suite in group:
            for stress in (False, True):
                for row in families.generate(suite, seed, stress):
                    key = row["kind"], tuple(row["args"])
                    if key not in seen:
                        rows.append(row)
                        seen.add(key)
    return rows


def probes(points, n=16):
    # Stratify over the ordered samples. The wire unit is 0.1 nm.
    n = min(len(points), n)
    return [
        [round(v * 1e10) for v in points[(2 * i + 1) * len(points) // (2 * n)]] for i in range(n)
    ]


def prepare(exe, folder, seed):
    import families

    rows = inputs(seed)
    noise.validate_fresh(
        [[r[k] for k in ("suite", "seed", "stress", "index", "kind", "args")] for r in rows]
    )
    for half in (0, 1):
        group = rows[half::2]
        stage = folder / f"new{seed}_{half}"
        families.write(stage, group)
        path = stage.with_suffix(".fs")
        samples = [probes(witness.samples(exe, r)) for r in group]
        coords = json.dumps(samples, separators=(",", ":"))
        control = (
            Path(__file__)
            .with_name("precision.fs")
            .read_text()
            .replace("vector(p[0],p[1],p[2])*meter", "vector(p[0],p[1],p[2])*meter/10000000000")
        )
        script = path.read_text().replace(
            "    const data =", "    const probes = " + coords + ";\n    const data ="
        )
        i = script.index("        if (evaluateQueryCount(context,solids) > 0)")
        script = script[:i] + control + script[i:]
        if len(script) >= 90000:
            raise ValueError("batch too large")
        path.write_text(script)
        print(stage.name, len(group), len(script))
        yield path, group, samples


def capture(exe, folder, seed, unavailable):
    with TemporaryDirectory() as tmp:
        for path, rows, samples in prepare(exe, Path(tmp), seed):
            if path.stem in unavailable:
                print("Unavailable", path.stem, len(rows))
                continue
            key = sha256(path.read_bytes()).hexdigest()
            reply = json.loads((folder / (key + ".json")).read_text())
            numbers = [item["value"] for item in reply["result"]["value"]]
            for row, pts, data in zip(
                rows, samples, witness.decode(numbers, len(rows)), strict=True
            ):
                native, forward, points, alt, moved = data
                if moved[:2] != native[:2]:
                    raise ValueError("pose changed counts")
                kind, args = row["kind"], row["args"]
                exact, local = [parity.run(exe, kind, args, mode) for mode in parity.MODES]
                yield [
                    row["suite"],
                    seed,
                    int(row["stress"]),
                    row["index"],
                    kind,
                    args,
                    native,
                    exact,
                    local,
                    len(pts),
                    forward,
                    len(points),
                    witness.reverse(exe, row, points),
                    alt,
                    moved,
                ]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--capture", type=Path)
    parser.add_argument(
        "--unavailable",
        action="append",
        default=[],
        choices=[f"new{s}_{i}" for s in SEEDS for i in (0, 1)],
        help="Name a whole batch excluded by a failed request",
    )
    args = parser.parse_args()
    if args.capture:
        rows = [r for seed in SEEDS for r in capture(args.exe, args.folder, seed, args.unavailable)]
        noise.validate_fresh(rows)
        with args.capture.open("x") as f:
            for row in rows:
                print(json.dumps(row, separators=(",", ":")), file=f)
    else:
        args.folder.mkdir(exist_ok=True, parents=True)
        for seed in SEEDS:
            list(prepare(args.exe, args.folder, seed))
