"""Measure median process peak RSS and kernel wall time on a tiled unit cube."""
import argparse
import hashlib
import os
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory, TemporaryFile


def child_peak(command, env):
    # wait4 returns this child's high-water mark even if a previous job was larger.
    with TemporaryFile() as out:
        pid = os.posix_spawn(
            command[0], command, env,
            file_actions=[(os.POSIX_SPAWN_DUP2, out.fileno(), 1)],
        )
        _, status, usage = os.wait4(pid, 0)
        if status:
            raise RuntimeError((command, os.waitstatus_to_exitcode(status)))
        out.seek(0)
        return out.read(), usage.ru_maxrss / (1048576 if sys.platform == "darwin" else 1024)


def sample(exe, grid, task, path, workers):
    result, mib = child_peak([exe, str(grid), task, str(path)],
                             dict(os.environ, RAYON_NUM_THREADS=str(workers)))
    return int(result) / 1e6, mib


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.digest()


def profile(args, grid, folder):
    hashes = {}
    for task in ("build", "xt_write", "step_write", "xt_read", "step_read", "mesh", "cut"):
        fmt = task.split("_")[0]
        path = folder / fmt
        results = []
        for workers in args.workers:
            times, peaks = [], []
            for _ in range(args.repeat):
                ms, mib = sample(args.exe, grid, task, path, workers)
                if task.endswith("_write"):
                    sha = digest(path)
                    if hashes.setdefault(fmt, sha) != sha:
                        raise ValueError(f"inconsistent {fmt} exports")
                times.append(ms)
                peaks.append(mib)
            results.append(f"{median(times):.2f} | {median(peaks):.1f}")
        print(f"| {6*grid*grid} | {task} | " + " | ".join(results) + " |", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=lambda s: str(Path(s).resolve()))
    parser.add_argument("grids", nargs="*", type=int, default=[32, 64])
    parser.add_argument("--workers", nargs="+", type=int, default=[1, 4])
    parser.add_argument("--repeat", type=int, default=3)
    args = parser.parse_args()
    if sys.platform not in ("darwin", "linux") or min(args.repeat, *args.workers) < 1:
        parser.error("requires macOS or Linux and positive repeat and worker counts")
    print("| Faces | Task | " + " | ".join(f"{n}T ms | {n}T MiB" for n in args.workers) + " |")
    print("|---:|---|" + "---:|---:|" * len(args.workers))
    for grid in args.grids:
        with TemporaryDirectory() as tmp:
            profile(args, grid, Path(tmp))
