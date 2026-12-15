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
        observations = json.loads(baseline.read_text())
        # The three new operations are covered by analytic controls below
        # until independent observations are available after the API reset.
        self.assertEqual(set(r.CASES) - set(observations), {"union", "rims", "offset"})
        for name, observed in observations.items():
            with self.subTest(case=name):
                current, raw = r.fixture(name, "x_t")
                _, step = r.fixture(name, "step")
                for measurement in (current, r.decode(raw), r.decode(step, "step")):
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
        ref = [1, 0, 0, 1, 2] + [0] * 12
        self.assertEqual(r.measure("/studio", ref), ("REST", ref[:5]))

    def test_failed_return_keeps_measurement(self):
        def results(name, fmt, raw, expected):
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

    @patch("referee.request")
    def test_refine_only_inside_supplied_bounds(self, request):
        body = {"type": "SOLID", "faces": [{}], "edges": [], "vertices": []}
        mass = {"hasMass": False, "volume": [1.01, 0.99, 1.02], "periphery": [2, 2, 2]}
        expected = [1, 0, 0, 1, 2] + [0] * 12
        for low in (0.99, 1.001):
            mass["volume"][1] = low
            request.side_effect = [
                {"bodies": [body]}, {"bodies": {"-all-": mass}},
                {"result": {"value": [{"value": x} for x in [1] + expected]}}]
            stage, values = r.measure("/studio", expected)
            self.assertEqual("refined" in stage, low < 1)
            self.assertEqual(r.compare(expected, values)[0], low < 1)

    def test_lens_against_disk_integrals(self):
        # At z above the midplane each disk has squared radius R²-(a+z)².
        # Three-point Gauss integrates the quartic moments exactly.
        from math import pi, sqrt
        radius, a, h = 0.02, 0.012, 0.008
        transverse = axial = 0
        for t, w in [(-sqrt(0.6), 5/9), (0, 8/9), (sqrt(0.6), 5/9)]:
            z = h * (1+t) / 2
            r2 = radius**2 - (a+z)**2
            dm = pi * r2 * h * w
            transverse += dm * (r2/4 + z*z)
            axial += dm * r2/2
        expected = [2, 1, 0, 2*pi*h*h*(radius-h/3), 4*pi*radius*h,
                    0, 0, a, transverse, 0, 0, 0, transverse, 0, 0, 0, axial]
        passed, row = r.compare(expected, r.fixture("lens", "native")[0])
        self.assertTrue(passed, row)

    def test_wall_samples_never_override_mass_differences(self):
        good = [1, 297, 3.47e-18, 2.49e-16, 0, 0.05]
        self.assertTrue(r.wall_check(good)[0])
        for i in range(6):
            bad = good.copy()
            bad[i] += 1
            self.assertFalse(r.wall_check(bad)[0])
        with self.assertRaises(r.RefereeError):
            r.wall_check(good[:-1])

        def results(name, fmt, raw, expected):
            altered = expected[:5]
            altered[3] *= 1.001
            yield "REST", altered
            yield "return", r.decode(raw)
            yield "wall", good

        ok, table = r.report([("spline", "x_t")], results)
        self.assertFalse(ok)
        self.assertIn("DIFF", table)
        self.assertIn("297 samples", table)

    def test_sector_against_frustum_and_two_cut_faces(self):
        from math import hypot, pi
        base, top, height = 0.02, 0.01, 0.03
        slant = hypot(height, base - top)
        volume = pi * height * (base**2 + base*top + top**2) / 9
        area = pi * (base**2 + top**2 + (base+top)*slant) / 3 + (base+top)*height
        values, _ = r.fixture("sector", "native")
        passed, row = r.compare(values, [5, 9, 6, volume, area])
        self.assertTrue(passed, row)

    @patch.dict(r.os.environ, {"ONSHAPE_ACCESS_KEY": "test", "ONSHAPE_SECRET_KEY": "test"})
    @patch("referee.time.sleep")
    @patch("referee.http.client.HTTPSConnection")
    def test_long_limit_stops_batch_and_preserves_results(self, connect, sleep):
        response = connect.return_value.getresponse.return_value
        response.status = 429
        response.getheader.return_value = "3600"
        response.read.return_value = b"unlogged diagnostic"

        def results(name, fmt, raw, expected):
            yield "REST", expected[:5]
            yield "return", r.decode(r.export("/studio"))

        cases = [("sector", "x_t"), ("sector", "step"), ("block", "native")]
        ok, table = r.report(cases, results)
        self.assertFalse(ok)
        self.assertIn("REST | 5/9/6", table)
        self.assertIn("wait at least 3600 s", table)
        self.assertEqual(table.count("SKIPPED rate limit"), 2)
        self.assertNotIn("unlogged diagnostic", table)
        connect.assert_called_once()
        sleep.assert_not_called()

    @patch.dict(r.os.environ, {"ONSHAPE_ACCESS_KEY": "test", "ONSHAPE_SECRET_KEY": "test"})
    @patch("referee.time.sleep")
    @patch("referee.http.client.HTTPSConnection")
    def test_short_limit_retries_with_a_cap(self, connect, sleep):
        response = connect.return_value.getresponse.return_value
        response.status = 429
        response.getheader.return_value = "5"
        with self.assertRaises(r.RateLimited):
            r.request("/studio")
        self.assertEqual(connect.call_count, 4)
        self.assertEqual(sleep.call_count, 3)
        sleep.assert_called_with(5)

    def check_operation(self, name, counts, volume, area, z):
        ref = counts + [volume, area, 0, 0, z]
        for fmt in r.FORMATS:
            with self.subTest(case=name, fmt=fmt):
                local, raw = r.fixture(name, fmt)
                observed = r.decode(raw, fmt) if raw else local
                ok, row = r.compare(observed, ref)
                self.assertTrue(ok, row)
                self.assertTrue(r.compare(local, observed)[0])

    def test_union_of_two_equal_spheres(self):
        from math import pi
        radius, half_distance = 0.02, 0.012
        cap = radius - half_distance
        v = 8 * pi * radius**3 / 3 - 2 * pi * cap**2 * (radius - cap / 3)
        a = 4 * pi * radius * (radius + half_distance)
        self.check_operation("union", [2, 1, 0], v, a, half_distance)

    def test_fillet_both_rims(self):
        from math import pi
        radius, height, d = 0.02, 0.03, 0.002
        q = radius - d
        # Each end has disk radius q + sqrt(d² - z²) over 0 <= z <= d.
        end = q*q*d + pi*q*d*d/2 + 2*d**3/3
        v = pi * (radius**2 * (height - 2*d) + 2 * end)
        a = 2 * pi * (q*q + radius * (height - 2*d) + 2*d*(pi*q/2 + d))
        self.check_operation("rims", [5, 4, 0], v, a, height/2)

    def test_offset_cone_and_both_caps(self):
        from math import hypot, pi
        height, d, slope = 0.03, 0.002, 1/3
        # At fixed z, a normal offset increases radius by d / cos(angle).
        shift = d * hypot(1, slope)
        b, t = 0.02 + shift + d*slope, 0.01 + shift - d*slope
        h = height + 2*d
        total = b*b + b*t + t*t
        v = pi * h * total / 3
        a = pi * (b*b + t*t + (b+t) * hypot(b-t, h))
        z = -d + h * (b*b + 2*b*t + 3*t*t) / (4 * total)
        self.check_operation("offset", [3, 2, 0], v, a, z)
