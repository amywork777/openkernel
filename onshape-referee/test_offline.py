"""Offline replay must fail closed on incomplete observations."""

import math
import unittest
from unittest.mock import patch

import noise
import offline


class Replay(unittest.TestCase):
    def test_observations_are_complete_and_disjoint(self):
        rows = list(offline.population("recent")) + list(offline.population("targeted"))
        self.assertEqual(len(rows), 218)
        points = offline.samples()
        self.assertEqual({noise.identity(row) for row in rows}, points.keys())
        self.assertEqual(sum(map(len, points.values())), 10447 + 1898)
        for row in rows:
            self.assertEqual(len(points[noise.identity(row)]), row[11])

    def test_reading_cannot_replace_geometry(self):
        row = next(offline.population("recent"))
        truth = row[6]
        estimate = [*truth[:2], truth[2] * 1.0001, *truth[3:]]
        with (
            patch("offline.parity.run", return_value=truth),
            patch("offline.witness.reverse", return_value=0.0),
        ):
            for readings in [(estimate, 0), ([2, *truth[1:]], 1), ([*truth[:-1], math.nan], 1)]:
                with patch("offline.measure", return_value=readings), self.assertRaises(ValueError):
                    list(offline.replay("unused", [row]))
            with patch("offline.measure", return_value=(estimate, 1)):
                (result,) = offline.replay("unused", [row])
                self.assertTrue(result["analytic_calibrated"])
                self.assertFalse(result["estimate_calibrated"])
