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
        self.assertEqual(run.execute([sys.executable, '-c', 'print("bad")'], 5)['status'], 'invalid_output')

    def test_manifest_paths_and_hashes(self):
        manifest = json.loads((Path(__file__).parent/'manifest.json').read_text())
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
