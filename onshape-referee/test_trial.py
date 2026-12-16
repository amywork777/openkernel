"""Keep the first readings and boundary witnesses for every registered trial."""

import json
from pathlib import Path
import unittest
from tempfile import TemporaryDirectory
from unittest.mock import patch

import noise
import trial


class Trial(unittest.TestCase):
    def setUp(self):
        self.raw = [1, 4, 0.01, 0.1, 0, 0, 0]
        self.estimate = [*self.raw[:-1], 2e-7]
        self.row = [
            "example",
            0,
            0,
            0,
            "sample",
            [2.5] * 7,
            self.raw,
            self.raw,
            self.estimate,
            1,
            5,
        ]
        self.batch = dict(name="batch", rows=[self.row])
        self.plan = dict(limits=vars(noise.frozen()[0]), batches=[self.batch])
        self.result = [*self.row[:6], self.estimate, 1.1e-8, 0.0, [0] * 3, self.raw, [[0] * 3]]

    def test_unseen_and_frozen(self):
        trial.validate(self.plan)
        for batches in ([], [dict(rows=[])], [self.batch, dict(rows=[])]):
            with self.assertRaisesRegex(ValueError, "empty trial or batch"):
                trial.validate(dict(self.plan, batches=batches))
        with self.assertRaises(ValueError):
            trial.validate(self.plan, [self.plan])
        with self.assertRaises(ValueError):
            trial.validate(dict(self.plan, limits={}))
        self.row[-2] = 0
        with self.assertRaises(ValueError):
            trial.validate(self.plan)

    def test_separate_estimate_and_pose(self):
        (entry,) = trial.compare(self.plan, [self.result])
        self.assertEqual(entry["analytic_calibrated"], 0)
        self.assertEqual(entry["estimate_calibrated"], 1)
        self.assertEqual(entry["self_calibrated"], 0)
        self.assertEqual(entry["boundary"], 0)
        with patch("trial.sections.properties", return_value=self.raw[2:]):
            (entry,) = trial.compare(self.plan, [self.result])
            self.assertEqual(entry["control_native"], 0)
            self.assertEqual(entry["control_analytic"], 1)
            self.assertEqual(entry["estimate_calibrated"], 1)
        for sample in (
            [],
            [self.result] * 2,
            [["other", *self.result[1:]]],
            [[*self.result[:-1], []]],
        ):
            with self.assertRaises(ValueError):
                list(trial.compare(self.plan, sample))

    def test_capture_only_accepts_registered_binary_and_payload(self):
        with TemporaryDirectory() as tmp, patch("trial.witness.reverse", return_value=0.0):
            folder = Path(tmp)
            script = folder / "batch.fs"
            script.write_bytes(b"test")
            key = trial.digest(script)
            self.batch["sha256"] = key
            self.plan["binary"] = key
            nums = [0, 0, 1, *self.estimate, 1.1e-8, 1, *([0] * 6), *self.raw[1:]]
            cache = folder / (key + ".json")
            cache.write_text(json.dumps(dict(result=dict(value=[dict(value=x) for x in nums]))))
            self.assertEqual(list(trial.capture(script, folder, self.plan)), [self.result])
            with self.assertRaises(ValueError):
                list(trial.capture(cache, folder, self.plan))
            self.batch["sha256"] = "bad"
            with self.assertRaises(ValueError):
                list(trial.capture(script, folder, self.plan))

    def test_registered_trials_disjoint(self):
        previous = []
        for path in sorted(Path(__file__).parent.glob("trial-*.plan.json")):
            plan = json.loads(path.read_text())
            trial.validate(plan, previous)
            previous.append(plan)
            rows = list(trial.cases(plan))
            self.assertEqual(len({r[0] for r in rows}), 9)
            self.assertEqual(len({r[4] for r in rows}), 63)
            for seed in {r[1] for r in rows}:
                self.assertEqual(sum(r[1] == seed for r in rows), 131)
            observed = path.with_suffix("").with_suffix(".jsonl")
            if observed.exists():
                results = list(trial.compare(plan, noise.read(observed)))
                self.assertEqual(len(rows), len(results))

    def test_preflight_reports_all_missing_or_changed_assets_without_replies(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            exe = folder / "frozen"
            exe.write_bytes(b"pinned executable")
            script = folder / "batch.fs"
            script.write_bytes(b"pinned script")
            self.plan["binary"] = trial.digest(exe)
            self.batch["sha256"] = trial.digest(script)
            trial.verify_assets(exe, folder, self.plan)
            exe.write_bytes(b"rebuilt executable")
            script.unlink()
            with self.assertRaisesRegex(
                ValueError, "registered executable: SHA-256 mismatch; batch: missing"
            ):
                trial.verify_assets(exe, folder, self.plan)
            with patch("trial.witness.reverse") as reverse:
                with self.assertRaises(ValueError):
                    list(trial.capture(exe, folder, self.plan))
                reverse.assert_not_called()
