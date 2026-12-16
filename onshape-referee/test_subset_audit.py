import unittest
import noise
from subset_audit import failures


class Attribution(unittest.TestCase):
    def test_combined_counts_do_not_shift_measurement_labels(self):
        native=[1,3,1.,2.,0.,0.,0.]
        for index,name in [(0,'counts'),(1,'counts'),(2,'volume'),(3,'area'),(4,'centroid')]:
            changed=native.copy();changed[index]+=1.
            self.assertEqual(failures(native,changed,noise.Thresholds()),[name])

    def test_centroid_calibration_does_not_mask_area_or_counts(self):
        native=[1,3,1.,2.,0.,0.,0.]
        changed=[1,3,1.,2.000001,5e-8,0.,0.]
        self.assertEqual(failures(native,changed,noise.Thresholds()),['area','centroid'])
        self.assertEqual(failures(native,changed,noise.frozen()[0]),['area'])
        changed[1]=4
        self.assertEqual(failures(native,changed,noise.frozen()[0]),['counts','area'])

    def test_cached_subset_preserves_denominator_and_all_seven_controls(self):
        import json
        from pathlib import Path
        from subset_audit import audit
        root=Path(__file__).parent/'subsets'
        plan=json.loads((root/'trial-02-subset-01.plan.json').read_text())
        observations=list(noise.read(root/'trial-02-subset-01-resume.jsonl'))
        result=audit(plan,observations)
        self.assertEqual((result['denominator'],result['strict_passes'],result['calibrated_passes']),(128,94,121))
        self.assertEqual(result['count_matches'],128)
        self.assertEqual(result['strict_failure_categories']['centroid'],23)
        misses=[r for r in result['cases'] if r['calibrated_failures']]
        self.assertEqual(len(misses),7)
        for row in misses:
            independent=row['independent']
            self.assertIsNotNone(independent)
            for key in ['convergence','local_analytic_drift']:
                volume,area,centroid=independent[key]
                self.assertLess(volume,1e-12)
                self.assertLess(area,1e-12)
                self.assertLess(centroid,1e-12)
            self.assertLessEqual(max(row['forward_m'],row['reverse_m']),1e-8)
