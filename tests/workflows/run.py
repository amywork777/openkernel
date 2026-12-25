"""Runs a workflow suite on OpenKernel and on Open CASCADE and grades both.

    python -B tests/workflows/run.py SUITE --out DIR [--probe EXE] [--kernel openkernel|occt]
        [--only TEXT] [--jobs 4] [--by-hand] [--label NAME]

Every solid goes through a STEP file, whichever kernel made it, and the same
referee (measure.py) reads both. A case is `pass`, `wrong` (a solid came out
and is not the right one), `refused` (an error and no solid) or `timeout`.
Where the outline asks for the impossible the right answer is a refusal.
Results are written to DIR/SUITE-KERNEL[-LABEL].json.
"""
import argparse
import collections
import importlib
import json
import os
import queue
import select
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))
SUITES = {"strip": "strip", "s-curve": "s_curve", "classic": "classic"}
DEADLINE = 90


def grade_file(suite, case, path):
    from measure import grade, measure
    found = measure(path, suite.may_be_sharp(case))
    # Where conventions differ a case has several right answers, and is
    # graded against the one it comes nearest to.
    known = case["exact"] if isinstance(case["exact"], list) else [case["exact"]]
    near = min(known, key=lambda e: abs(found.get("volume", 0.0) - e[0]))
    status, why = grade(found, *near[:2])
    found["natural_faces"] = near[2]
    if len(known) > 1:
        found["convention"] = known.index(near)
    return dict(status=status, why=why, **found)


def attempt(suite, args, case):
    step = Path(args.out) / f"{args.suite}-{args.kernel}{args.tail}" / f"{case['id']}.step"
    row = {"id": case["id"]}
    if args.kernel == "occt":
        from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer
        start = time.perf_counter()
        try:
            shape = suite.build(case)
        except Exception as error:
            row.update(status="refused", why=f"{type(error).__name__}: {error}"[:160])
            shape = None
        row["seconds"] = round(time.perf_counter() - start, 4)
        if shape is not None:
            writer = STEPControl_Writer()
            writer.Transfer(shape, STEPControl_AsIs)
            writer.Write(str(step))
    else:
        words = [args.probe, args.suite, str(suite.FILE), case["id"], str(step)] + ["--by-hand"] * args.by_hand
        try:
            ran = subprocess.run(words, capture_output=True, text=True, timeout=DEADLINE)
        except subprocess.TimeoutExpired:
            return dict(row, status="timeout", why=f"over {DEADLINE} s")
        if ran.returncode:
            return dict(row, status="refused", crash=True, why="crash: " + ran.stderr.strip()[-300:])
        said = json.loads(ran.stdout)
        row["seconds"] = round(said["seconds"], 4)
        if said["status"] == "refused":
            row.update(status="refused", why=said["reason"][:300])
        else:
            row.update({k: said[k] for k in ("own_faults", "own_volume", "own_area")})
            if said["step"] != "ok":
                return dict(row, status="wrong", why=said["step"])
    if case["exact"] is None:
        refused = row.get("status") == "refused"
        return dict(row, status="pass" if refused else "wrong",
                    why=("rightly refused: " + row["why"]) if refused else "made a solid of an impossible sketch")
    return row if row.get("status") == "refused" else {**row, **grade_file(suite, case, step)}


def worker(suite, args, cases):
    """Answers case names on stdin with one JSON line each."""
    for line in sys.stdin:
        case = cases[line.strip()]
        try:
            row = attempt(suite, args, case)
        except Exception as error:
            row = {"id": case["id"], "status": "error", "why": f"referee: {type(error).__name__}: {error}"[:300]}
        sys.stdout.write("\nROW" + json.dumps(row) + "\n")
        sys.stdout.flush()


def manage(words, todo, rows, lock, log):
    """Feeds one worker; replaces it if a kernel crashes or hangs."""
    child = None
    while True:
        try:
            name = todo.get_nowait()
        except queue.Empty:
            break
        if child is None or child.poll() is not None:
            child = subprocess.Popen(words, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.DEVNULL, text=False, bufsize=0)
        child.stdin.write(name.encode() + b"\n")
        held, row, end = b"", None, time.monotonic() + DEADLINE + 30
        while row is None and time.monotonic() < end:
            if select.select([child.stdout], [], [], 0.5)[0]:
                more = os.read(child.stdout.fileno(), 65536)
                if not more:
                    break
                held += more
            for line in held.split(b"\n")[:-1]:
                if line.startswith(b"ROW"):
                    row = json.loads(line[3:])
        if row is None:
            hung = child.poll() is None and time.monotonic() >= end
            child.kill()
            child.wait()
            row = {"id": name, "status": "timeout" if hung else "refused", "crash": not hung,
                   "why": "no answer in time" if hung else "the kernel's process died"}
        with lock:
            rows[name] = row
            log.write(json.dumps(row) + "\n")
            log.flush()
    if child is not None:
        child.stdin.close()
        child.wait()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("suite", choices=SUITES)
    parser.add_argument("--out", required=True)
    parser.add_argument("--probe", default=str(ROOT / "target/release/examples/workflows"))
    parser.add_argument("--kernel", default="openkernel", choices=["openkernel", "occt"])
    parser.add_argument("--only", default="")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--by-hand", action="store_true")
    parser.add_argument("--label", default="")
    parser.add_argument("--resume", action="store_true",
                        help="keep the rows a stopped run with the same probe left behind")
    parser.add_argument("--worker", action="store_true")
    args = parser.parse_args()
    args.tail = f"-{args.label}" if args.label else ""
    suite = importlib.import_module(SUITES[args.suite])
    cases = suite.load()
    if args.worker:
        return worker(suite, args, cases)
    (Path(args.out) / f"{args.suite}-{args.kernel}{args.tail}").mkdir(parents=True, exist_ok=True)
    names = [n for n in cases if args.only in n]
    todo, rows, lock = queue.Queue(), {}, threading.Lock()
    held = Path(args.out) / f"{args.suite}-{args.kernel}{args.tail}.rows"
    if args.resume and held.exists():
        # The last line may have been cut off when the run was stopped.
        whole = [line for line in held.read_text().split("\n")[:-1] if line]
        rows = {row["id"]: row for row in map(json.loads, whole) if row["id"] in names}
    for name in names:
        if name not in rows:
            todo.put(name)
    log = held.open("w")
    log.writelines(json.dumps(row) + "\n" for row in rows.values())
    log.flush()
    words = [sys.executable, "-B", *sys.argv, "--worker"]
    threads = [threading.Thread(target=manage, args=(words, todo, rows, lock, log)) for _ in range(args.jobs)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    log.close()
    done = [rows[n] for n in names]
    path = Path(args.out) / f"{args.suite}-{args.kernel}{args.tail}.json"
    path.write_text(json.dumps(done, indent=1) + "\n")
    table = collections.defaultdict(collections.Counter)
    for row in done:
        table[row["id"].split("-")[0]][row["status"]] += 1
        table["all"][row["status"]] += 1
    for group, counts in table.items():
        print(f"{group:10} {counts['pass']:4}/{sum(counts.values()):<4}", dict(counts))


if __name__ == "__main__":
    main()
