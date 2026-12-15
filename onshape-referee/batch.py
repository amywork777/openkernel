"""Resume a small set of synthetic operations in the original public workspace."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import re
import time

import referee as r

# No arbitrary file or destination arguments. The sector XT studio is
# the completed translation from the first comparison, under target/.
CASES = ("sector", "union", "rims", "offset")
ID = r"[0-9a-f]{24}"


def save(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data))
    tmp.replace(path)


def load(path):
    return json.loads(path.read_text()) if path.exists() else {}


def workspace(studio):
    match = re.fullmatch(f"/partstudios(/d/{ID}/w/{ID})/e/{ID}", studio)
    if not match:
        raise r.RefereeError("invalid sector checkpoint")
    return match[1]


def run(name, root, pause=time.sleep):
    """One fixture per invocation. Cache jobs, measurements and raw returns."""
    if name not in CASES:
        raise r.RefereeError("unknown batch fixture")
    base = root / "target"
    old = (base / "sector-x_t.studio").read_text().strip()
    ws = workspace(old)
    cache = base / "referee-batch" / hashlib.sha256(ws.encode()).hexdigest()[:16]
    cache.mkdir(parents=True, exist_ok=True)
    deadline = base / "onshape-retry-utc"
    if deadline.exists():
        earliest = datetime.fromisoformat(deadline.read_text().strip())
        if datetime.now(timezone.utc) < earliest:
            raise r.RateLimited("deferred until " + earliest.isoformat())
    formats = ("x_t", "step") if name == "sector" else r.FORMATS

    def checkpoint(fmt):
        # A changed input invalidates only its own observations. A failed
        # decode can be retried from the original downloaded return.
        expected, raw = r.fixture(name, fmt)
        data = raw or r.native.script(name).encode()
        key = hashlib.sha256(data).hexdigest()
        path = cache / f"{name}-{fmt}-{key}.json"
        state = load(path)
        if name == "sector" and fmt == "x_t":
            state["studio"] = old
        return expected, raw, state, path

    def results(case, fmt, raw, expected):
        if fmt == "native":
            if "build" not in state:
                elements = r.request("/documents" + ws + "/elements")
                ids = [e["id"] for e in elements if e["elementType"] == "PARTSTUDIO"
                       and e["name"] == "Part Studio 1"]
                if len(ids) != 1 or not re.fullmatch(ID, ids[0]):
                    raise r.RefereeError("missing synthetic construction studio")
                state["build"] = r.construct("/partstudios" + ws + "/e/" + ids[0], case)
                save(path, state)
            yield "build", state["build"]
            return
        if "studio" not in state:
            if "job" not in state:
                job = r.submit(ws, case + "." + fmt, raw)
                if job["requestState"] == "ACTIVE":
                    state["job"] = job["id"]
                    save(path, state)
            else:
                if not re.fullmatch(ID, state["job"]):
                    raise r.RefereeError("invalid translation ID")
                job = r.request("/translations/" + state["job"])
            state["studio"] = r.translated(ws, job)
            save(path, state)
        studio = state["studio"]
        if workspace(studio) != ws:
            raise r.RefereeError("unexpected translated workspace")
        if not (case == "sector" and fmt == "x_t"):
            if "mass" not in state:
                state["mass"] = r.measure(studio, expected)
                save(path, state)
            yield state["mass"]
        file = path.with_suffix(".xt")
        if not file.exists():
            raw_return = r.export(studio)
            tmp = file.with_suffix(".tmp")
            tmp.write_bytes(raw_return)
            tmp.replace(file)
        yield "return", r.decode(file.read_bytes())

    def guarded(*args):
        try:
            yield from results(*args)
        except r.RateLimited as exc:
            # Persist the service's delay even when the caller exits.
            retry = datetime.fromtimestamp(time.time() + exc.delay + 5, timezone.utc)
            deadline.write_text(retry.isoformat())
            raise

    for fmt in formats:
        expected, raw, state, path = checkpoint(fmt)
        if state.get("reported"):
            continue
        start = "return" if name == "sector" and fmt == "x_t" else None
        ok, table = r.report([(name, fmt)], guarded, initial_stage=start,
                             prepare=lambda *_: (expected, raw))
        with (root / "REFEREE.md").open("a") as log:
            log.write(table)
        print(table, flush=True)
        if not ok:
            return False
        state["reported"] = True
        save(path, state)
        if fmt != formats[-1]:
            pause(10)
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", choices=CASES, required=True)
    parser.add_argument("--live", required=True, action="store_true")
    args = parser.parse_args()
    if not all(os.getenv(k) for k in ("ONSHAPE_ACCESS_KEY", "ONSHAPE_SECRET_KEY")):
        parser.error("source the Onshape environment first")
    try:
        raise SystemExit(0 if run(args.case, r.ROOT) else 1)
    except r.RefereeError as exc:
        parser.error(str(exc))
