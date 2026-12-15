"""Offline checks for the native batch fixture and scoring conventions."""

from collections import Counter
import csv
import json
import math
import unittest

from parity import CACHE, scores


class FamilyParity(unittest.TestCase):
    def test_cache_coverage(self):
        seen = set()
        counts = Counter()
        kinds = set()
        for line in CACHE.read_text().splitlines():
            suite, seed, stress, index, kind, args, result = json.loads(line)
            key = suite, seed, stress, index
            self.assertNotIn(key, seen)
            seen.add(key)
            counts[suite] += 1
            kinds.add(kind)
            self.assertEqual((len(args), len(result)), (7, 7))
            self.assertTrue(all(map(math.isfinite, args + result)))
            self.assertTrue(all(x > 0 for x in result[:4]))
        self.assertEqual(len(kinds), 63)
        self.assertEqual(counts.pop("disputed"), 23)
        self.assertEqual(counts.pop("holdout"), 32)
        self.assertEqual((len(counts), sum(counts.values())), (9, 660))

    def test_separate_geometry_and_measurement_errors(self):
        ref = [1, 6, 1e-5, 0.01, 0, 0, 0]
        self.assertEqual(scores(ref, ref), (True,) * 5)
        self.assertEqual(scores(ref, [2, *ref[1:]]), (False,) * 5)
        self.assertEqual(scores(ref, [1, 7, *ref[2:]]), (True, False, True, True, False))
        self.assertEqual(scores(ref, [*ref[:6], 2e-8]), (True, True, True, False, False))
        self.assertEqual(scores(ref, [1, 6, 1.1e-5, *ref[3:]]), (True, True, False, False, False))

    def test_corner_controls_retain_rotated_vertices(self):
        with CACHE.with_name("resolution-probes.csv").open() as f:
            rows = list(csv.DictReader(f))
        self.assertEqual(len(rows), 243)
        touch = [r for r in rows if r["series"] == "touch"]
        a, b = touch[0], touch[6]
        self.assertEqual(float(b["faces"]), 6)
        self.assertTrue(math.isclose(float(a["volume_m3"]), float(b["volume_m3"]), rel_tol=1e-9))
        self.assertTrue(
            any(
                abs(x - 50) > 1e-5 and abs(x + 25) > 1e-5
                for x, _ in json.loads(b["bottom_vertices_mm"])
            )
        )
