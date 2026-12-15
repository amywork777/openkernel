"""Compare up to three synthetic XT fixtures. Never upload STEP or arbitrary files."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import time

import quota
import referee as r

ID = r"[0-9a-f]{24}"
HISTORY = json.loads(Path(__file__).with_name("xt-history.json").read_text())


def save(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, allow_nan=False))
    tmp.replace(path)


def workspace(studio):
    match = re.fullmatch(f"/partstudios(/d/{ID}/w/{ID})/e/{ID}", studio)
    if not match:
        raise r.RefereeError("invalid synthetic studio checkpoint")
    return match[1]


def run(names, root, pause=time.sleep):
    names = list(dict.fromkeys(names))
    if not 1 <= len(names) <= 3 or not set(names) <= set(r.CASES):
        raise r.RefereeError("expected one to three synthetic cases")
    with quota.session(root):
        cache = root / ".referee"
        sent = False
        for name in names:
            expected, raw = r.fixture(name, "x_t")
            key = hashlib.sha256(raw).hexdigest()
            path = cache / f"{name}-x_t-{key}.json"
            state = json.loads(path.read_text()) if path.exists() else {}
            file = path.with_suffix(".xt")
            legacy = HISTORY.get(name) == key
            if legacy and name != "sector":
                print(f"{name} unchanged, historical XT result in REFEREE.md")
                continue

            # A local decode can be repeated after a reader fix without
            # another export, even during cooldown or below reserve.
            if not file.exists():
                if state.get("returned"):
                    raise r.RefereeError("missing cached XT, restore local cache")
                r.check_deadline(root)
                # The request checks its specific endpoint before sending.
                quota.current.get().check_account()
                if sent:
                    pause(10)
                sent = True

            def results(case, fmt, data, reference):
                if not file.exists():
                    with r.backoff(root):
                        download(cache, name, key, raw, path, state, file)
                yield "return", r.decode(file.read_bytes())

            ok, table = r.report([(name, "x_t")], results, initial_stage="return",
                                 prepare=lambda *_: (expected, raw))
            # Cache failures as well as successes. A repeated comparison
            # still checks the current model against the stored return.
            row = table.splitlines()[-1]
            if state.get("row") != row:
                with (root / "REFEREE.md").open("a") as log:
                    log.write(table)
                state["row"] = row
                save(path, state)
            print(row, flush=True)
            if not ok:
                return False
    return True


def download(cache, name, key, raw, path, state, file):
    sector = cache / "sector-x_t.studio"
    if not sector.exists():
        raise r.RefereeError("missing synthetic workspace checkpoint")
    old = sector.read_text().strip()
    ws = workspace(old)
    if name == "sector" and key == HISTORY["sector"]:
        state["studio"] = old
    if "studio" not in state:
        if "job" in state:
            if not re.fullmatch(ID, state["job"]):
                raise r.RefereeError("invalid translation ID")
            job = r.request("/translations/" + state["job"])
        elif "translation" in state:
            job = state["translation"]
        else:
            job = r.submit(ws, name + ".x_t", raw)
            if job["requestState"] == "ACTIVE":
                state["job"] = job["id"]
            else:
                state["translation"] = {k: job.get(k) for k in ("requestState", "resultElementIds")}
            save(path, state)
        state["studio"] = r.translated(ws, job)
        save(path, state)
    if workspace(state["studio"]) != ws:
        raise r.RefereeError("unexpected translated workspace")
    raw_return = r.export(state["studio"])
    tmp = file.with_suffix(".tmp")
    tmp.write_bytes(raw_return)
    tmp.replace(file)
    state["returned"] = True
    save(path, state)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", choices=r.CASES, action="append", required=True)
    parser.add_argument("--format", choices=["x_t"], default="x_t")
    parser.add_argument("--live", required=True, action="store_true")
    args = parser.parse_args()
    if not all(os.getenv(k) for k in ("ONSHAPE_ACCESS_KEY", "ONSHAPE_SECRET_KEY")):
        parser.error("source the Onshape environment first")
    try:
        return 0 if run(args.case, r.ROOT) else 1
    except (r.RefereeError, quota.Stop) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    raise SystemExit(main())
