"""Public synthetic fixtures only. No arbitrary upload paths or remote hosts."""
import argparse
import base64
import http.client
import json
import math
import os
import secrets
import subprocess
import time
from contextlib import contextmanager
from datetime import date, datetime, timezone
from email.utils import parsedate_to_datetime
from pathlib import Path
from urllib.parse import urlsplit

import native


class RefereeError(ValueError):
    """Diagnostics safe to include in the public report."""


class RateLimited(RefereeError):
    """Further calls to this account should wait."""

    def __init__(self, message, delay=3600):
        super().__init__(message)
        self.delay = delay


def retry_seconds(value):
    if value.isascii() and value.isdigit() and len(value) <= 10:
        return int(value)
    try:
        when = parsedate_to_datetime(value)
        if when.tzinfo is not None:
            return max(0, math.ceil(when.timestamp() - time.time()))
    except (ValueError, TypeError, OverflowError, OSError):
        pass
    raise RateLimited("rate limited, retry later")


def check_deadline(root):
    deadline = root / "target/onshape-retry-utc"
    if deadline.exists():
        earliest = datetime.fromisoformat(deadline.read_text().strip())
        if datetime.now(timezone.utc) < earliest:
            raise RateLimited("deferred until " + earliest.isoformat())


@contextmanager
def backoff(root):
    # Check outside the handler so checking too soon never moves a deadline.
    check_deadline(root)
    try:
        yield
    except RateLimited as exc:
        retry = datetime.fromtimestamp(time.time() + exc.delay + 5, timezone.utc)
        (root / "target/onshape-retry-utc").write_text(retry.isoformat())
        raise


def request(path, data=None, content="application/json", binary=False):
    host = "cad.onshape.com"
    path = "/api/v17" + path
    auth = os.environ["ONSHAPE_ACCESS_KEY"] + ":" + os.environ["ONSHAPE_SECRET_KEY"]
    headers = {"Authorization": "Basic " + base64.b64encode(auth.encode()).decode(),
               "Content-Type": content, "Accept": "application/octet-stream" if binary else "application/json"}
    for attempt in range(4):
        conn = http.client.HTTPSConnection(host, timeout=60)
        try:
            conn.request("GET" if data is None else "POST", path, data, headers)
            response = conn.getresponse()
            raw = response.read()
        finally:
            conn.close()
        if response.status == 429:
            retry = response.getheader("Retry-After")
            delay = retry_seconds(retry) if retry else 15 * 2**attempt
            if delay > 120 or attempt == 3:
                detail = f"wait at least {delay} s" if retry else "retry later"
                raise RateLimited(f"rate limited, {detail}", delay if retry else 3600)
            time.sleep(max(delay, 2))
            continue
        if binary and response.status == 307:
            dest = urlsplit(response.getheader("Location"))
            if dest.scheme != "https" or not dest.hostname or not dest.hostname.endswith(".onshape.com"):
                raise RefereeError("unexpected export redirect")
            host = dest.hostname
            path = dest.path + "?" + dest.query
            continue
        if not 200 <= response.status < 300:
            raise RefereeError(f"Onshape HTTP {response.status}")
        return raw if binary else json.loads(raw)
    raise RefereeError("too many redirects")


def workspace():
    doc = request("/documents", json.dumps({
        "name": "OpenKernel synthetic interchange tests", "isPublic": True
    }).encode())
    return "/d/" + doc["id"] + "/w/" + doc["defaultWorkspace"]["id"]


def submit(ws, filename, raw):
    boundary = secrets.token_hex(24)
    marker = ("--" + boundary).encode()
    data = bytearray()
    for key in ("storeInDocument", "translate", "flattenAssemblies", "importWithinDocument"):
        data.extend(marker + f'\r\nContent-Disposition: form-data; name="{key}"\r\n\r\ntrue\r\n'.encode())
    data.extend(marker + f'\r\nContent-Disposition: form-data; name="file"; filename="{filename}"\r\n'.encode())
    data.extend(b"Content-Type: application/octet-stream\r\n\r\n" + raw + b"\r\n" + marker + b"--\r\n")
    return request("/translations" + ws, data, "multipart/form-data; boundary=" + boundary)


def upload(ws, filename, raw):
    return translated(ws, submit(ws, filename, raw))


def translated(ws, job):
    for delay in (1, 2, 4, 8, 16, 32, 32):
        if job["requestState"] != "ACTIVE":
            break
        time.sleep(delay)
        job = request("/translations/" + job["id"])
    if job["requestState"] != "DONE":
        raise RefereeError("translation failed or timed out")
    if len(job.get("resultElementIds") or []) != 1:
        raise RefereeError("expected one translated element")
    eid, = job["resultElementIds"]
    return "/partstudios" + ws + "/e/" + eid


ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/debug/examples/referee"


def fixture(name, fmt):
    meta, raw = subprocess.check_output([BIN, name, fmt], env={}).split(b"\n", 1)
    return json.loads(meta), raw


def measure(studio, expected):
    bodies = request(studio + "/bodydetails")["bodies"]
    if len(bodies) != 1:
        raise RefereeError("expected one body")
    body, = bodies
    if body["type"] != "SOLID":
        raise RefereeError("expected solid")
    counts = [len(body[k]) for k in ("faces", "edges", "vertices")]
    mass = request(studio + "/massproperties")["bodies"]["-all-"]
    volume, area = mass["volume"], mass["periphery"]
    values = counts + [volume[0], area[0]]
    if mass["hasMass"]:
        values += mass["centroid"][:3]
    # The API returns an estimate, lower and upper bounds. Only refine
    # in-bounds differences. Preserve topology and any measured centroid.
    if (counts == expected[:3] and not compare(expected, values)[0]
            and all(len(span) == 3 and span[1] <= ref <= span[2]
                    for ref, span in zip(expected[3:5], (volume, area)))):
        refined = construct(studio, None)
        if counts != refined[:3]:
            raise RefereeError("inconsistent imported topology")
        stage = f"REST refined (initial ΔV {volume[0]-expected[3]:+.3g}, ΔA {area[0]-expected[4]:+.3g})"
        values[3:5] = refined[3:5]
        return stage, values
    return "REST", values


def export(studio):
    return request(studio + "/parasolid?version=12.0", binary=True)


def decode(raw, fmt="x_t"):
    mode, label = {"x_t": ("read", "XT"), "step": ("read-step", "STEP")}[fmt]
    proc = subprocess.run([BIN, mode], input=raw, capture_output=True, env={}, timeout=30)
    if proc.returncode:
        raise RefereeError(f"{label} read failed")
    return json.loads(proc.stdout)


CASES = tuple(native.BUILD)
FORMATS = ("native", "x_t", "step")


def evaluate(studio, script):
    data = json.dumps({"script": script}).encode()
    result = request(studio + "/featurescript", data).get("result")
    if not result:
        raise RefereeError("FeatureScript evaluation failed")
    return [item["value"] for item in result["value"]]


def construct(studio, name):
    values = evaluate(studio, native.script(name))
    if len(values) != 18 or values[0] != 1:
        raise RefereeError("expected one native solid")
    return values[1:]


def compare(expected, actual):
    """Return signed deltas in SI units, with Euclidean centre error."""
    if len(expected) != 17 or len(actual) not in (5, 8, 17):
        raise RefereeError("incomplete measurements")
    delta = [a - b for a, b in zip(actual, expected)]
    ok = actual[:3] == expected[:3]
    ok &= all(math.isclose(actual[i], expected[i], rel_tol=1e-8) for i in (3, 4))
    centre = "—"
    if len(actual) >= 8:
        error = math.dist(expected[5:8], actual[5:8])
        ok &= error <= 1e-8
        centre = f"{error:.3g}"
    inertia = "—"
    if len(actual) == 17:
        # Scale by the whole tensor. Individual products can be zero by symmetry.
        relative = math.dist(expected[8:], actual[8:]) / math.hypot(*expected[8:])
        ok &= relative <= 1e-8
        inertia = f"{relative:.3g}"
    counts = "/".join(f"{n:g}" for n in actual[:3])
    return ok, f"{counts} | {delta[3]:+.3g} | {delta[4]:+.3g} | {centre} | {inertia} | {'pass' if ok else 'DIFF'}"


def wall_check(values):
    if len(values) != 6 or not all(math.isfinite(v) for v in values):
        raise RefereeError("incomplete wall measurements")
    walls, count, radius, normal, bottom, top = values
    end = max(abs(bottom), abs(top - 0.05))
    ok = (walls == 1 and count == 297 and 0 <= radius <= 1e-8
          and 0 <= normal <= 1e-8 and end <= 1e-8)
    stage = (f"{walls:g} wall, {count:g} samples, max errors "
             f"radius {radius:.3g} m, normal {normal:.3g}, ends {end:.3g} m")
    return ok, f"{stage} | — | — | — | — | — | {'pass' if ok else 'DIFF'}"


def report(cases, results, *, initial_stage=None, prepare=fixture):
    lines = [f"\n## {date.today()} · Live Onshape comparisons\n",
             "F/E/V are observed counts. Differences are observed minus local.",
             "A dash marks unavailable mass properties.\n",
             "| Fixture | Input | Stage | F/E/V | ΔV m³ | ΔA m² | Centre error m | Relative inertia error | Result |",
             "|---|---|---|---|---:|---:|---:|---:|---|"]
    passed = True
    remaining = iter(cases)
    for name, fmt in remaining:
        prefix = f"| {name} | {fmt} |"
        stage = "fixture"
        try:
            expected, raw = prepare(name, fmt)
            stage = initial_stage or ("build" if fmt == "native" else "import")
            for stage, actual in results(name, fmt, raw, expected):
                if stage == "wall":
                    ok, row = wall_check(actual)
                else:
                    ok, data = compare(expected, actual)
                    row = f"{stage} | {data}"
                lines.append(f"{prefix} {row} |")
                passed &= ok
                stage = "wall" if stage == "return" else "return"
        except (ValueError, KeyError, TypeError, OSError, http.client.HTTPException,
                subprocess.SubprocessError) as exc:
            # Never write response bodies, request headers or URLs to the log.
            reason = str(exc) if isinstance(exc, RefereeError) else type(exc).__name__
            lines.append(f"{prefix} {stage} | — | — | — | — | — | ERROR {reason} |")
            passed = False
            if isinstance(exc, RateLimited):
                for pending, kind in remaining:
                    lines.append(f"| {pending} | {kind} | pending | — | — | — | — | — | SKIPPED rate limit |")
                break
    return passed, "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--live", action="store_true", required=True,
                        help="create a public document and import generated parts")
    parser.add_argument("--case", choices=CASES, action="append")
    parser.add_argument("--format", choices=FORMATS, action="append")
    args = parser.parse_args()
    cases = [(n, f) for n in args.case or CASES for f in args.format or FORMATS]
    if not all(os.getenv(k) for k in ("ONSHAPE_ACCESS_KEY", "ONSHAPE_SECRET_KEY")):
        parser.error("source the Onshape environment first")
    if not BIN.is_file():
        parser.error("build the referee example first")
    try:
        with backoff(ROOT):
            ws = workspace()
            if any(f == "native" for _, f in cases):
                elements = request("/documents" + ws + "/elements")
                template, = [e["id"] for e in elements if e["elementType"] == "PARTSTUDIO"]
                empty = "/partstudios" + ws + "/e/" + template
    except RefereeError as exc:
        parser.error(f"workspace setup failed: {exc}")

    def live(name, fmt, raw, expected):
        if fmt == "native":
            yield "build", construct(empty, name)
            return
        studio = upload(ws, name + "." + fmt, raw)
        yield measure(studio, expected)
        yield "return", decode(export(studio))
        if name == "spline" and fmt == "x_t":
            yield "wall", evaluate(studio, native.WALL)

    def guarded(*args):
        with backoff(ROOT):
            yield from live(*args)

    passed, text = report(cases, guarded)
    with (ROOT / "REFEREE.md").open("a") as out:
        out.write(text)
    print(text)
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
