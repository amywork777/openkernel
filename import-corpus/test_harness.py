import copy
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

import fetch
import run


class HarnessTests(unittest.TestCase):
    def test_comparison_detects_shift_volume_and_invalid_shape(self):
        part = dict(volume=2., area=3., centre=[1., 2., 3.], faults=0,
                    faces=6, edges=12, vertices=8)
        native = dict(status='ok', measurement=dict(parts=[part]))
        referee = dict(part, valid=True)
        self.assertEqual(run.compare(native, referee)['status'], 'match')
        for key, value in [('volume', 3.), ('centre', [0., 0., 0.]), ('valid', False)]:
            self.assertEqual(run.compare(native, dict(referee, **{key: value}))['status'], 'mismatch')
        broken = copy.deepcopy(native)
        broken['measurement']['parts'][0]['volume'] = None
        self.assertEqual(run.compare(broken, referee)['status'], 'unavailable')

    def test_subprocess_timeout_crash_and_bad_json(self):
        self.assertEqual(run.execute([sys.executable, '-c', 'import time; time.sleep(10)'], .05)['status'], 'timeout')
        self.assertEqual(run.execute([sys.executable, '-c', 'raise ValueError()'], 5)['status'], 'error')
        result=run.execute([sys.executable, '-c', 'print("bad")'], 5)
        self.assertEqual(result['status'], 'invalid_output')
        self.assertGreaterEqual(result['seconds'],0.)

    def test_unresolved_native_faults_are_not_import_success(self):
        code = 'import json; print(json.dumps({"parts":[{"faults":1}]}))'
        self.assertEqual(run.execute([sys.executable, '-c', code], 5)['status'], 'invalid_topology')
        rows = [{'native': {'status':'error'}, 'native_healing': {'status':'invalid_topology'}}]
        self.assertEqual(run.summarize(rows)['imported_after_native_repair'], 0)

    def test_summary_reports_healing_losses_separately_from_best_import(self):
        rows = [dict(native=dict(status='ok'), native_healing=dict(status='ok'),
                     comparison=dict(status='match'),
                     native_repair_comparison=dict(status=status))
                for status in ['match', 'mismatch', 'unavailable']]
        rows.append(dict(native=dict(status='ok'), comparison=dict(status='match')))
        summary = run.summarize(rows)
        self.assertEqual(summary['mass_match_after_native_repair'], 4)
        self.assertEqual(summary['native_repair_mass_match'], 1)
        self.assertEqual(summary['mass_matches_lost_by_healing'], 2)

    def test_sheet_comparison_uses_area_centroid(self):
        part = dict(volume=0.,area=3.,centre=[1.,2.,3.],faults=0,faces=1,edges=4,vertices=4)
        native = dict(status='ok',measurement=dict(parts=[part]))
        self.assertEqual(run.compare(native,dict(part,valid=True))['status'],'match')

    def test_referee_cache_requires_matching_inputs_and_output(self):
        with tempfile.TemporaryDirectory() as directory:
            report=Path(directory)/'report.json'
            healed=Path(directory)/'healed.step'
            healed.write_text('model')
            data=dict(source_sha256='source',probe_sha256='probe',healed_sha256=run.digest(healed),
                      interpreter=str(Path(sys.executable).resolve()))
            report.write_text(json.dumps(data))
            self.assertEqual(run.cached_reference(report,healed,'source','probe',sys.executable),data)
            self.assertIsNone(run.cached_reference(report,healed,'changed','probe',sys.executable))
            self.assertIsNone(run.cached_reference(report,healed,'source','changed',sys.executable))
            healed.write_text('modified')
            self.assertIsNone(run.cached_reference(report,healed,'source','probe',sys.executable))

    def test_manifest_paths_and_hashes(self):
        manifest = json.loads((Path(__file__).parent/'manifest.json').read_text())
        self.assertGreaterEqual(len(manifest['models']),100)
        self.assertEqual(len({e['sha256'] for e in manifest['models']}),len(manifest['models']))
        self.assertEqual(len({e['id'] for e in manifest['models']}), len(manifest['models']))
        for entry in manifest['models']:
            self.assertEqual(len(bytes.fromhex(entry['sha256'])), 32)
            self.assertEqual(Path(entry['file']).name, entry['file'])
            self.assertTrue(entry['license'])

    def test_archive_member_verified_without_extracting_other_files(self):
        with tempfile.TemporaryDirectory() as directory:
            cache = Path(directory)
            url = 'https://example.invalid/models.zip'
            archive = cache/(hashlib.sha256(url.encode()).hexdigest()+'.zip')
            data = b'ISO-10303-21;'
            with zipfile.ZipFile(archive, 'w') as z:
                z.writestr('sample.step', data)
                z.writestr('../outside', b'unwanted')
            entry = dict(url=url, file='sample.step', member='sample.step',
                         sha256=hashlib.sha256(data).hexdigest(),
                         archive_sha256=run.digest(archive))
            fetch.acquire(entry, cache)
            self.assertEqual((cache/'sample.step').read_bytes(), data)
            self.assertEqual(len(list(cache.iterdir())), 2)
            entry['sha256'] = '0'*64
            with self.assertRaises(ValueError):
                fetch.acquire(entry, cache)


if __name__ == '__main__':
    unittest.main()
