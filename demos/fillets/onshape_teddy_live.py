"""Live Onshape run: import three bears, five fillet features, one STEP export.
At most 14 requests, no retries. Reuses the project's existing public synthetic
document, so neither endpoint on hold in REFEREE.md (create, evaluate) is used.
No credentials are written; replies are saved with ids blanked."""
import base64, fcntl, http.client, json, math, os, re, secrets, sys, time
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import urlsplit
sys.path.insert(0, str(Path(__file__).parent))
from onshape_teddy import CONVEX, CONCAVE, SPACING, fillet
REPO = Path.home() / "Desktop/Code/openkernel"
OUT = Path(__file__).resolve().parents[1]
STATE = OUT / "onshape-state.json"
MAX = 14
c, s = math.cos(math.radians(67.5)), math.sin(math.radians(67.5))
# After one family is rounded, each edge left is a straight half and a curve
# that carries on tangent to it into the middle: a point on each.
def perm(x, y): return [(x, y, y), (y, x, y), (y, y, x)]
CONCAVE_LEFT = CONCAVE + perm(1 + c, 1 + s)
CONVEX_LEFT = CONVEX + perm(3 - c, 3 - s)
STEPS = [
    (0, "convex-then-concave 1 convex", CONVEX, False),
    (0, "convex-then-concave 2 concave", CONCAVE_LEFT, True),
    (1, "concave-then-convex 1 concave", CONCAVE, False),
    (1, "concave-then-convex 2 convex", CONVEX_LEFT, True),
    (2, "all-six", CONVEX + CONCAVE, False),
]
state = json.loads(STATE.read_text()) if STATE.exists() else {"calls": []}
def save(): STATE.write_text(json.dumps(state, indent=1) + "\n"); STATE.chmod(0o600)
def blank(text): return re.sub(r"[0-9a-fA-F]{24}", "<id>", text)
def stop(why): state["stopped"] = why; save(); raise SystemExit("STOP: " + why)

def call(kind, path, data=None, content="application/json", binary=False):
    host, path = "cad.onshape.com", "/api/v17" + path
    auth = base64.b64encode((os.environ["ONSHAPE_ACCESS_KEY"] + ":" + os.environ["ONSHAPE_SECRET_KEY"]).encode()).decode()
    for hop in range(3):
        if len(state["calls"]) >= MAX: stop(f"limit of {MAX} calls")
        last = [r for r in state["calls"] if r["kind"] == kind and r.get("remaining")]
        if last and int(last[-1]["remaining"]) <= 5: stop(f"{kind}: rate window nearly used")
        row = {"kind": kind, "time": time.strftime("%FT%T%z")}
        state["calls"].append(row); save()
        conn = http.client.HTTPSConnection(host, timeout=120)
        try:
            conn.request("GET" if data is None else "POST", path, data, {"Authorization": "Basic " + auth,
                "Content-Type": content, "Accept": "application/octet-stream" if binary else "application/json"})
            r = conn.getresponse(); raw = r.read()
        finally: conn.close()
        row.update(status=r.status, remaining=r.getheader("X-Rate-Limit-Remaining")); save()
        print(kind, r.status, "remaining", row["remaining"], flush=True)
        if r.status == 307 and binary:
            to = urlsplit(r.getheader("Location"))
            if to.scheme != "https" or not (to.hostname or "").endswith(".onshape.com"): stop("unexpected redirect")
            host, path = to.hostname, to.path + ("?" + to.query if to.query else ""); continue
        if r.status == 429:
            wait = r.getheader("Retry-After") or "3600"; row["retry_after"] = wait
            if wait.isdigit():
                (REPO / ".referee/onshape-retry-utc").write_text(datetime.fromtimestamp(time.time() + int(wait) + 5, timezone.utc).isoformat())
            stop("HTTP 429, not retried")
        if not 200 <= r.status < 300:
            row["error"] = blank(raw[:800].decode("utf-8", "replace")); stop(f"HTTP {r.status} on {kind}: {row['error']}")
        if binary: return raw
        reply = json.loads(raw)
        (OUT / "replies").mkdir(exist_ok=True)
        (OUT / "replies" / f"{len(state['calls']):02d}-{kind}.json").write_text(blank(json.dumps(reply, indent=1)))
        return reply
    stop("too many redirects")

def wait(kind, job):
    for delay in (12, 25, 45):
        if job["requestState"] != "ACTIVE": break
        time.sleep(delay); job = call(kind + "-poll", "/translations/" + job["id"])
    if job["requestState"] != "DONE": stop(f"{kind}: {job['requestState']} {job.get('failureReason')}")
    return job

def main():
    text = (REPO / "REFEREE.md").read_text()
    left = int(re.search(r"^\| Onshape Free \| \d+ \| \d+ \| (\d+) \|", text, re.M)[1])
    if left - MAX <= 300: stop("annual reserve")
    if datetime.now(timezone.utc) < datetime.fromisoformat((REPO / ".referee/onshape-retry-utc").read_text().strip()): stop("cooldown")
    ws = re.search(r"/d/[0-9a-f]{24}/w/[0-9a-f]{24}", (REPO / ".referee/sector-x_t.studio").read_text())[0]
    if "studio" not in state:
        if any(r["kind"] == "upload" for r in state["calls"]): stop("upload already sent; look before sending again")
        b = secrets.token_hex(24); m = ("--" + b).encode(); d = bytearray()
        for k in ("storeInDocument", "translate", "flattenAssemblies", "importWithinDocument"):
            d += m + f'\r\nContent-Disposition: form-data; name="{k}"\r\n\r\ntrue\r\n'.encode()
        d += m + b'\r\nContent-Disposition: form-data; name="file"; filename="three-bears.step"\r\nContent-Type: application/octet-stream\r\n\r\n' + (OUT / "three-bears.step").read_bytes() + b"\r\n" + m + b"--\r\n"
        job = wait("import", call("upload", "/translations" + ws, bytes(d), "multipart/form-data; boundary=" + b))
        found = job.get("resultElementIds") or []
        if len(found) != 1: stop(f"expected one Part Studio, got {len(found)}")
        state["studio"] = "/partstudios" + ws + "/e/" + found[0]; save()
    done = state.setdefault("features", [])
    for copy, name, points, chain in STEPS[len(done):]:
        earlier = [f for f in done if f["copy"] == copy]
        if earlier and earlier[-1]["status"] == "ERROR":
            done.append({"name": name, "copy": copy, "status": "NOT RUN, first step refused"}); save(); continue
        body = fillet(name, copy, points)
        for p in body["feature"]["parameters"]:
            if p["parameterId"] == "tangentPropagation": p["value"] = chain
        reply = call("feature", state["studio"] + "/features", json.dumps(body).encode())
        fs = reply.get("featureState") or {}
        done.append({"name": name, "copy": copy, "tangent_propagation": chain, "status": fs.get("featureStatus"), "state": fs}); save()
        print("  ", name, json.dumps(fs)[:400], flush=True)
    if "export" not in state:
        job = wait("export", call("export", state["studio"] + "/translations", json.dumps({"formatName": "STEP", "storeInDocument": False, "translate": True}).encode()))
        state["export"] = job.get("resultExternalDataIds") or []; save()
    target = OUT / "parasolid-three-bears.step"
    if not target.exists():
        (fid,) = state["export"]
        target.write_bytes(call("download", "/documents/d/" + ws.split("/")[2] + "/externaldata/" + fid, binary=True))
    print("calls", len(state["calls"]))

with (REPO / ".referee/quota.lock").open("a") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    main()
