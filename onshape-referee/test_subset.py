import unittest
import subset


class Subset(unittest.TestCase):
    def test_selection_is_reproducible_unique_and_bounded(self):
        for seed in ['00' * 32, 'ab' * 32]:
            selected = subset.choose(seed, 262, 128)
            self.assertEqual(selected, subset.choose(seed, 262, 128))
            self.assertEqual(len(set(selected)), 128)
            self.assertTrue(all(0 <= i < 262 for i in selected))
        self.assertNotEqual(subset.choose('00'*32,262,128), subset.choose('ab'*32,262,128))
        with self.assertRaises(ValueError):
            subset.choose('00', 262, 262)

    def test_literal_geometry_and_probe_values_survive(self):
        script = 'const data = [[1.12345678901234567890],[2],[3]];\nconst probes = [[[1e-20]],[[2]],[[3]]];\nreturn data;'
        expected = 'const data = [[1.12345678901234567890],[3]];\nconst probes = [[[1e-20]],[[3]]];\nreturn data;'
        self.assertEqual(subset.script_subset(script, [0, 2], 3), expected)
        for indices in [[2,0], [0,0], [-1], [3]]:
            with self.assertRaises(ValueError):
                subset.script_subset(script,indices,3)
        with self.assertRaises(ValueError):
            subset.script_subset(script,[0],4)
