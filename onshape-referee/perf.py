"""Matched wall times for constructing validated synthetic solids."""
import json
from statistics import median
from subprocess import check_output
from time import perf_counter_ns

import occt
import referee as r


def report(name):
    exe = r.ROOT / "target/release/examples/referee"
    lines = check_output([exe, "timings", name], env={}).splitlines()
    if len(lines) != 32:
        raise ValueError("incomplete Rust timing samples")
    rust = []
    native = []
    for line in lines:
        elapsed, data = line.split(maxsplit=1)
        start = perf_counter_ns()
        body = occt.build(name)
        duration = perf_counter_ns() - start
        valid, values = occt.measure(body)
        ok, row = occt.compare(name, "build", json.loads(data), valid, values)
        if not ok:
            raise ValueError(f"{name} invalid sample {row}")
        rust.append(int(elapsed)/1e6)
        native.append(duration/1e6)
        del body
    def stats(values):
        measured = values[1:]
        return f"{median(measured):.3f} | {min(measured):.3f}–{max(measured):.3f}"
    print(f"| {name} | {stats(rust)} | {stats(native)} |", flush=True)


if __name__ == "__main__":
    for case in ("bore", "lens", "union", "rejoined", "rims", "rounded", "offset"):
        report(case)
