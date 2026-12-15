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
