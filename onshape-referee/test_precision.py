"""Offline controls. The native score does not change with the diagnosis."""

from collections import Counter
import json
import math
import unittest
import parity
import precision
import sections
import witness


class Controls(unittest.TestCase):
    def test_independent_section_must_resolve_the_miss(self):
        ref = [1, 4, 1, 1, 0, 0, 0]
        local = [1, 4, 1, 1, 0, 0, 2e-8]
        self.assertFalse(precision.checks(ref, local)[-1])
        self.assertEqual(precision.classify(ref, local, 0, 0, None), "unresolved")
        self.assertEqual(precision.classify(ref, local, None, 0, local[2:]), "unresolved")
        self.assertEqual(precision.classify(ref, local, 0, 0, ref[2:]), "unresolved")
        self.assertEqual(precision.classify(ref, local, 0, 0, local[2:]), "measurement")
        self.assertEqual(precision.classify(ref, local, 0, 2e-8, local[2:]), "boundary")
        self.assertEqual(
            precision.classify(ref, ref, 2e-8, 0, None), "pass_with_boundary_difference"
        )

    def test_reject_partial_and_out_of_order_measurements(self):
        header = [0, 2, 1, 1, 3, 0.001, 0.03, 0, 0, 0.02]
        data = header + [0, 1, 0, 0, 0.02] + header[7:] + header[4:]
        ((native, w, points, _, moved),) = witness.decode(data, 1)
        self.assertEqual(native, moved)
        self.assertEqual(w, 0)
        self.assertEqual(points, [[0, 0, 0.02]])
        for bad in (
            data[:-1],
            data + [1],
            [1] + data[1:],
            data[:2] + [0] + data[3:],
            data[:-1] + [float("nan")],
        ):
            with self.assertRaises(ValueError):
                list(witness.decode(bad, 1))

    def test_straight_weighted_meridian(self):
        for k, h in [("barrel", 0.03), ("slice", 0.015)]:
            v, a, x, y, z = sections.properties(k, [50, 50, 30, 10, 0, 3, 2])
            self.assertAlmostEqual(v, math.pi * 0.01**2 * h, 13)
            self.assertAlmostEqual(a, math.tau * 0.01 * (0.01 + h), 12)
            self.assertEqual((x, y), (0.0, 0.0))
            self.assertAlmostEqual(z, h / 2, 12)

    def test_first_encounters_separate_from_development_set(self):
        original = [json.loads(line) for line in parity.CACHE.read_text().splitlines()]
        cases = [json.loads(line) for line in precision.CACHE.read_text().splitlines()]
        self.assertEqual([row[:7] for row in cases[: len(original)]], original)
        seen = {tuple(row[5]) for row in original}
        held = cases[len(original) :]
        self.assertEqual(Counter(row[1] for row in held), {s: 132 for s in precision.ROUNDS})
        population = Counter(
            (row[0], row[2], row[3], row[4])
            for row in original
            if row[1] == 1 and row[0] not in ("disputed", "holdout")
        )
        self.assertEqual(len({(r[4], tuple(r[5])) for r in held}), 524)
        for seed in precision.ROUNDS:
            self.assertEqual(
                Counter((row[0], row[2], row[3], row[4]) for row in held if row[1] == seed),
                population,
            )
        for _, _, _, _, _, args, native, exact, local, n, fwd, m, rev, alt, moved in held:
            self.assertNotIn(tuple(args), seen)
            self.assertTrue(
                all(map(math.isfinite, args + native + exact + local + alt + moved + [fwd, rev]))
            )
            self.assertEqual(moved[:2], native[:2])
            self.assertGreater(min(m, n), 0)
            self.assertGreaterEqual(min(fwd, rev), 0)
