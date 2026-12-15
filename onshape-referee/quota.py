"""Shared, fail-closed Onshape budget. No API requests to check usage."""
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
from datetime import date
from pathlib import Path
import fcntl
import re

LIMIT = 2500
RESERVE = 300
ROW = re.compile(r"^\| Onshape Free \| (\d+) \| (\d+) \| (\d+) \| (\d+|unknown) \| ([\d-]+) \|$", re.M)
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

    @classmethod
    def read(cls, root):
        path = root / "REFEREE.md"
        rows = ROW.findall(path.read_text())
        if len(rows) != 1:
            raise Stop("missing or ambiguous annual usage row")
        baseline, counted, left, header, reset = rows[0]
        budget = cls(path, int(baseline), int(counted), header, date.fromisoformat(reset))
        if budget.remaining != int(left):
            raise Stop("inconsistent remaining balance")
        return budget

    @property
    def remaining(self):
        return LIMIT - self.baseline - self.counted

    def check(self):
        if date.today() >= self.reset:
            raise Stop("verify annual reset before spending a new allocation")
        if self.remaining <= RESERVE or self.header != "unknown" and int(self.header) <= RESERVE:
            raise Stop("Onshape reserve reached")

    def save(self):
        row = (f"| Onshape Free | {self.baseline} | {self.counted} | {self.remaining} "
               f"| {self.header} | {self.reset} |")
        updated, n = ROW.subn(row, self.path.read_text())
        if n != 1:
            raise Stop("missing or ambiguous annual usage row")
        tmp = self.path.with_suffix(".md.tmp")
        tmp.write_text(updated)
        tmp.replace(self.path)

    def reserve(self):
        # Charge before sending. A lost reply might have spent a call.
        self.check()
        self.counted += 1
        self.save()

    def response(self, reply):
        value = reply.getheader("X-Rate-Limit-Remaining")
        if value is not None:
            if not re.fullmatch(r"[0-9]{1,10}", value):
                raise Stop("unrecognized remaining quota header")
            self.header = value
        if reply.status == 402:
            self.header = "0"
        if 400 <= reply.status < 600:
            self.counted -= 1
        self.save()


def reserve():
    budget = current.get()
    if budget is None:
        raise Stop("live calls require a locked referee batch")
    budget.reserve()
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
