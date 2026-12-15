"""The calibration cannot see local results or the new holdout."""

import unittest
import parity
import noise


class Noise(unittest.TestCase):
    def test_frozen_limits(self):
        limits, raw = noise.frozen()
        self.assertAlmostEqual(limits.centroid, 1.7401236657948278e-7, 16)
        self.assertAlmostEqual(limits.volume, 1.690926687721704e-7, 16)
        self.assertLess(raw.area, 1e-7)
        self.assertEqual(limits.area, 1e-7)

    def test_counts_and_small_values(self):
        a = [1, 8, 1e-9, 1e-5, 0, 0, 0]
        limits, _ = noise.frozen()
        for b in [a, [2, *a[1:]], [1, 7, *a[2:]], [*a[:2], 1.00001e-9, *a[3:]], [*a[:-1], 1e-7]]:
            self.assertEqual(all(noise.checks(a, b, noise.Thresholds())), parity.scores(a, b)[-1])
        self.assertFalse(all(noise.checks(a, [1, 7, *a[2:]], limits)))
        self.assertTrue(all(noise.checks(a, [*a[:-1], 1e-7], limits)))
        with self.assertRaises(ValueError):
            noise.calibrate([(a, [2, *a[1:]])])
        with self.assertRaises(ValueError):
            noise.calibrate([(a, a)])
        with self.assertRaises(ValueError):
            noise.checks(a, [*a[:-1], float("nan")], limits)

    def test_freshness_uses_arguments(self):
        sample = next(noise.read(noise.precision.CACHE))
        sample[1] = -1
        with self.assertRaises(ValueError):
            noise.validate_fresh([sample])
        sample[5][0] = 9999.123
        with self.assertRaises(ValueError):
            noise.validate_fresh([sample, sample])

    def test_held_out_archive(self):
        from collections import Counter
        import math

        rows = list(noise.read(noise.FRESH))
        noise.validate_fresh(rows)
        with self.assertRaises(ValueError):
            noise.validate_fresh(rows[:1], include_holdout=True)
        self.assertEqual(Counter(r[1] for r in rows), {32452843: 131, 49979687: 66})
        self.assertTrue(noise.TRAIN.isdisjoint(r[1] for r in rows))
        self.assertEqual(len(set(r[4] for r in rows)), 63)
        limits, _ = noise.frozen()
        for row in rows:
            self.assertEqual(row[6][:2], row[-1][:2])
            self.assertTrue(0 < row[9] <= 16 and row[11] > 0)
            self.assertTrue(all(math.isfinite(x) and x >= 0 for x in row[10:13:2]))
            s = noise.score(row, limits)
            for key, body in (("exact_", row[7]), ("", row[8])):
                self.assertEqual(s[key + "strict"], parity.scores(row[6], body)[-1])
                self.assertLessEqual(s[key + "strict"], s[key + "calibrated"])
                if row[6][:2] != body[:2]:
                    self.assertFalse(s[key + "calibrated"])

    def test_detail_samples(self):
        from collections import Counter
        import noise_replay

        self.assertEqual(
            Counter(d for _, d, _, _ in noise_replay.cases()), {"boundary": 17, "unresolved": 4}
        )

    def test_face_balance_on_plain_drill_controls(self):
        import noise_caps

        controls = [r for r in noise_caps.balance() if r["kind"] == "breakout"]
        self.assertEqual(len(controls), 4)
        for row in controls:
            for key in ("base_delta_mm2", "top_delta_mm2", "wall_delta_mm2", "volume_delta_mm3"):
                self.assertLess(abs(row[key]), 1e-8)
