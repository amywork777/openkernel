"""Offline builder and decoder for synthetic boundary and pose experiments."""

from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import parity


def samples(exe, row):
    output = subprocess.check_output(
        [exe, row["kind"], *map(str, row["args"]), "parasolid-compat", "samples"],
        text=True,
        timeout=30,
    )
    pts = [list(map(float, line.split())) for line in output.splitlines()]
    if not pts or not all(len(p) == 3 and all(map(isfinite, p)) for p in pts):
        raise ValueError("invalid sample")
    return pts


def point(p):
    return "[" + ",".join(f"{v:.13f}" for v in p) + "]"


def build(path, rows, probes):
    import families

    families.write(path, rows)
    f = path.with_suffix(".fs")
    if len(probes) != len(rows):
        raise ValueError("one sample set per body")
    coords = "[" + ",".join("[" + ",".join(map(point, pts)) + "]" for pts in probes) + "]"
    s = f.read_text().replace(
        "    const data =", "    const probes = " + coords + ";\n    const data ="
    )
    i = s.index("        if (evaluateQueryCount(context,solids) > 0)")
    s = s[:i] + Path(__file__).with_name("precision.fs").read_text() + s[i:]
    if len(s) >= 90000:
        raise ValueError("split the batch")
    f.write_text(s)


def batches(exe, folder, seed):
    """Write local inputs only. Use the same generators and order as families.py."""
    import families

    rows = []
    pts = []
    size = 0
    batch = 0
    for group in families.GROUPS:
        for suite in group:
            for stress in (False, True):
                for row in families.generate(suite, seed, stress):
                    probes = samples(exe, row)
                    cost = (
                        sum(len(point(p)) + 1 for p in probes)
                        + len(families.encode(families.recipe(row["kind"], row["args"])))
                        + 10
                    )
                    if size + cost > 73500 or len(rows) >= 24:
                        build(folder / f"s{seed}_{batch}", rows, pts)
                        rows = []
                        pts = []
                        size = 0
                        batch += 1
                    rows.append(row)
                    pts.append(probes)
                    size += cost
    if rows:
        build(folder / f"s{seed}_{batch}", rows, pts)


def decode(numbers, count):
    if not all(map(isfinite, numbers)):
        raise ValueError("invalid measurement")
    for i in range(count):
        if (
            len(numbers) < 12
            or numbers[0] != i
            or numbers[2] != 1
            or numbers[3] < 1
            or numbers[10] < 0
        ):
            raise ValueError(f"incomplete measurement {i}")
        n = int(numbers[11])
        end = 12 + 3 * n
        if n < 1 or n != numbers[11] or len(numbers) < end + 9:
            raise ValueError("truncated samples")
        points = [numbers[j : j + 3] for j in range(12, end, 3)]
        yield (
            numbers[3:10],
            numbers[10],
            points,
            numbers[end : end + 3],
            [numbers[3], *numbers[end + 3 : end + 9]],
        )
        numbers = numbers[end + 9 :]
    if numbers:
        raise ValueError("trailing values")


def reverse(exe, row, points):
    data = "".join(" ".join(map(str, p)) + "\n" for p in points)
    out = subprocess.check_output(
        [exe, row["kind"], *map(str, row["args"]), "parasolid-compat", "residuals"],
        input=data,
        text=True,
        timeout=30,
    )
    residuals = list(map(float, out.split()))
    if len(residuals) != len(points) or any(not isfinite(d) or d < 0 for d in residuals):
        raise ValueError("invalid local residuals")
    return max(residuals)


def capture(exe, folder, seed):
    """Regenerate every batch before reading cached numbers, so neither a
    stale local boundary nor a reordered input manifest can reuse a result.
    """
    records = []
    with TemporaryDirectory() as d:
        batches(exe, Path(d), seed)
        for path in sorted(Path(d).glob("*.fs"), key=lambda p: int(p.stem.split("_")[-1])):
            inputs = json.loads(path.with_suffix(".input").read_text())
            probes = json.loads(path.read_text().split("const probes = ")[1].split(";")[0])
            key = sha256(path.read_bytes()).hexdigest()
            reply = json.loads((folder / (key + ".json")).read_text())
            numbers = [item["value"] for item in reply["result"]["value"]]
            for row, pts, data in zip(inputs, probes, decode(numbers, len(inputs)), strict=True):
                native, forward, points, alt, moved = data
                if moved[:2] != native[:2]:
                    raise ValueError("pose changed topology")
                kind, args = row["kind"], row["args"]
                exact, local = [parity.run(exe, kind, args, mode) for mode in parity.MODES]
                records.append(
                    [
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
                        reverse(exe, row, points),
                        alt,
                        moved,
                    ]
                )
    if not records:
        raise ValueError("no batches")
    return records


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("seed", type=int)
    parser.add_argument(
        "--capture",
        type=Path,
        help="Read cached SHA-256 responses and create a new numeric JSONL file",
    )
    args = parser.parse_args()
    if args.capture:
        records = capture(args.exe, args.folder, args.seed)
        with args.capture.open("x") as f:
            for row in records:
                print(json.dumps(row, separators=(",", ":")), file=f)
    else:
        args.folder.mkdir(parents=True, exist_ok=True)
        batches(args.exe, args.folder, args.seed)
