"""Shared, fail-closed Onshape budget. No API requests to check usage."""
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path
import fcntl
import re

LIMIT = 2500
RESERVE = 300
ROW = re.compile(r"^\| Onshape Free \| (\d+) \| (\d+) \| (\d+) \| (\d+|unknown) \| ([\d-]+) \|$", re.M)
HOLDS = "Endpoint holds (remaining): "
ID = r"[0-9a-f]{24}"
WS = rf"/d/{ID}/w/{ID}"
STUDIO = rf"/partstudios{WS}/e/{ID}"
# Only store endpoint classes, never paths, document IDs or workspace IDs.
SCOPES = {
    "create": (True, "/documents"),
    "elements": (False, rf"/documents{WS}/elements"),
    "evaluate": (True, rf"{STUDIO}/featurescript"),
    "upload": (True, rf"/translations{WS}"),
    "poll": (False, rf"/translations/{ID}"),
    "export": (False, rf"{STUDIO}/parasolid"),
    "details": (False, rf"{STUDIO}/bodydetails"),
    "mass": (False, rf"{STUDIO}/massproperties"),
}


def scope(path, post):
    route = path.partition("?")[0]
    for name, (send, pattern) in SCOPES.items():
        if post == send and re.fullmatch(pattern, route):
            return name
    return None


current = ContextVar("quota", default=None)


class Stop(ValueError):
    pass


@dataclass
class Budget:
    path: Path
    baseline: int
    counted: int
    header: str
    reset: date
    holds: dict = field(default_factory=dict)
    endpoint: str | None = None

    @classmethod
    def read(cls, root):
        path = root / "REFEREE.md"
        text = path.read_text()
        rows = ROW.findall(text)
        if len(rows) != 1:
            raise Stop("missing or ambiguous annual usage row")
        baseline, counted, left, header, reset = rows[0]
        budget = cls(path, int(baseline), int(counted), header, date.fromisoformat(reset))
        if budget.remaining != int(left):
            raise Stop("inconsistent remaining balance")
        lines = [s for s in text.splitlines() if s.startswith(HOLDS)]
        if len(lines) > 1:
            raise Stop("ambiguous endpoint holds")
        if lines:
            for item in lines[0][len(HOLDS):].split(", "):
                key, _, value = item.partition("=")
                if (key not in SCOPES.keys() | {"all"} or key in budget.holds
                        or not re.fullmatch(r"[0-9]{1,10}", value) or int(value) > RESERVE):
                    raise Stop("invalid endpoint hold")
                budget.holds[key] = value
        if header != "unknown" and int(header) <= RESERVE and header not in budget.holds.values():
            budget.holds["all"] = header
        return budget

    @property
    def remaining(self):
        return LIMIT - self.baseline - self.counted

    def check_account(self):
        if date.today() >= self.reset:
            raise Stop("verify annual reset before spending a new allocation")
        if self.remaining <= RESERVE or "all" in self.holds:
            raise Stop("Onshape reserve reached")

    def check(self, endpoint=None):
        self.check_account()
        if endpoint in self.holds or self.holds and endpoint not in SCOPES:
            raise Stop("Onshape endpoint on hold")

    def save(self):
        row = (f"| Onshape Free | {self.baseline} | {self.counted} | {self.remaining} "
               f"| {self.header} | {self.reset} |")
        updated, n = ROW.subn(row, self.path.read_text())
        if n != 1:
            raise Stop("missing or ambiguous annual usage row")
        if self.holds:
            line = HOLDS + ", ".join(f"{k}={v}" for k, v in sorted(self.holds.items()))
            updated, n = re.subn("^" + re.escape(HOLDS) + ".*$", line, updated, flags=re.M)
            if n == 0:
                updated = updated.replace(row, row + "\n\n" + line)
        tmp = self.path.with_suffix(".md.tmp")
        tmp.write_text(updated)
        tmp.replace(self.path)

    def reserve(self, endpoint=None):
        # Charge before sending. A lost reply might have spent a call.
        self.check(endpoint)
        self.endpoint = endpoint if endpoint in SCOPES else None
        self.counted += 1
        self.save()

    def response(self, reply):
        value = reply.getheader("X-Rate-Limit-Remaining")
        if value is not None:
            if not re.fullmatch(r"[0-9]{1,10}", value):
                raise Stop("unrecognized remaining quota header")
            self.header = value
            if int(value) <= RESERVE:
                self.holds[self.endpoint or "all"] = value
        if reply.status == 402:
            self.header = "0"
            self.holds["all"] = "0"
        if 400 <= reply.status < 600:
            self.counted -= 1
        self.save()


def reserve(endpoint=None):
    budget = current.get()
    if budget is None:
        raise Stop("live calls require a locked referee batch")
    budget.reserve(endpoint)
    return budget


@contextmanager
def session(root):
    base = root / ".referee"
    base.mkdir(exist_ok=True)
    with (base / "quota.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        token = current.set(Budget.read(root))
        try:
            yield
        finally:
            current.reset(token)
