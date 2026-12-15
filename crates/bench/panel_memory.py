"""Compare release panel_perf executables on identical rational panel bytes."""
import argparse
import os
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory

from peak_memory import child_peak, digest


def profile(args, path):
    peaks = [[] for _ in args.exe]
    counts = [set() for _ in args.exe]
    fingerprint = None
    for i in range(args.repeat):
        order = range(len(args.exe))
        for j in (reversed(order) if i % 2 else order):
            cmd = [str(args.exe[j].resolve()), str(path), str(args.spans), str(args.chord)]
            result, mib = child_peak(cmd, os.environ)
            current = digest(path)
            if fingerprint is not None and current != fingerprint:
                raise ValueError("different STEP inputs")
            fingerprint = current
            lines = result.decode().splitlines()
            if len(lines) != 6 or not lines[-1].startswith("error "):
                raise ValueError("unexpected panel_perf report")
            peaks[j].append(mib)
            counts[j].update(int(line.split()[1]) for line in lines[:-1])
    print("| Binary | Triangles | Peak MiB |\n|---|---:|---:|")
    for exe, totals, samples in zip(args.exe, counts, peaks):
        count, = totals
        print(f"| {exe.name} | {count} | {median(samples):.1f} |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", nargs="+", type=Path)
    parser.add_argument("--spans", type=int, default=48)
    parser.add_argument("--chord", type=float, default=0.1, help="millimetres")
    parser.add_argument("--repeat", type=int, default=3)
    args = parser.parse_args()
    if sys.platform not in ("darwin", "linux") or args.repeat < 1 or not args.chord > 0:
        parser.error("requires macOS or Linux and positive repeat and chord")
    with TemporaryDirectory() as folder:
        profile(args, Path(folder) / "roof.step")
