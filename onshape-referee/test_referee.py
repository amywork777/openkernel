import json
from pathlib import Path
import unittest
from unittest.mock import patch

import referee as r


class Referee(unittest.TestCase):
    def test_generated_parts(self):
        for name in r.CASES:
            expected, raw = r.fixture(name, "x_t")
            self.assertTrue(r.compare(expected, r.decode(raw))[0])
            other, step = r.fixture(name, "step")
            self.assertTrue(r.compare(expected, other)[0])
            self.assertTrue(step.startswith(b"ISO-10303-21;"))

    def test_native_observations(self):
        baseline = Path(__file__).with_name("native-2026-12-14.json")
        for name, observed in json.loads(baseline.read_text()).items():
            with self.subTest(case=name):
                current, raw = r.fixture(name, "x_t")
                for measurement in (current, r.decode(raw)):
                    passed, row = r.compare(observed, measurement)
                    self.assertTrue(passed, row)

    def test_differences(self):
        ref = [6, 12, 8, 1e-5, 0.002, 0, 0, 0.01] + [1e-9, 0, 0] * 3
        self.assertTrue(r.compare(ref, ref[:5])[0])
        for i in range(len(ref)):
            wrong = ref.copy()
            wrong[i] += 0.0001
            self.assertFalse(r.compare(ref, wrong)[0])

    @patch("referee.time.sleep")
    @patch("referee.request")
    def test_poll(self, request, sleep):
        request.side_effect = [{"requestState": "ACTIVE", "id": "123"},
                               {"requestState": "DONE", "resultElementIds": ["part"]}]
        self.assertEqual(r.upload("/ws", "sphere.x_t", b"geom"), "/partstudios/ws/e/part")
        sleep.assert_called_once_with(1)
        request.assert_called_with("/translations/123")

    @patch("referee.request", return_value={"requestState": "DONE", "resultElementIds": None})
    def test_empty_translation(self, request):
        with self.assertRaises(r.RefereeError):
            r.upload("/ws", "sphere.x_t", b"geom")

    @patch("referee.request")
    def test_no_density(self, request):
        request.side_effect = [
            {"bodies": [{"type": "SOLID", "faces": [{}], "edges": [], "vertices": []}]},
            {"bodies": {"-all-": {"hasMass": False, "volume": [1], "periphery": [2]}}}]
        self.assertEqual(r.measure("/studio"), [1, 0, 0, 1, 2])

    def test_failed_return_keeps_measurement(self):
        def results(name, fmt, raw):
            yield "REST", r.fixture(name, fmt)[0][:5]
            raise r.RefereeError("XT read failed")

        ok, table = r.report([("sphere", "step")], results)
        self.assertFalse(ok)
        self.assertIn("REST | 1/0/0", table)
        self.assertIn("ERROR XT read failed", table)

    @patch("referee.request")
    def test_native_solid(self, request):
        for name in r.CASES:
            expected, data = r.fixture(name, "native")
            self.assertEqual(data, b"")
            request.return_value = {"result": {"value": [{"value": x} for x in [1] + expected]}}
            self.assertEqual(r.construct("/studio", name), expected)
        request.return_value = {"result": None}
        with self.assertRaises(r.RefereeError):
            r.construct("/studio", "block")
