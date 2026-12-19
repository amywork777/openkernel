import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import audit_replay as audit


class ReplayAuditTests(unittest.TestCase):
    def setUp(self):
        self.old = '/private/tmp/example-worktree'
        self.new = '/Users/example/project'
        self.baseline = {
            'provenance': {key: 1 for key in audit.PROVENANCE_KEYS},
            'summary': {'total': 1, 'mass_matches_lost_by_healing': 0},
            'results': [{
                'id': 'case', 'native': {'status': 'ok', 'seconds': 1.0},
                'occt': {'status': 'error', 'stderr':
                    'Traceback (most recent call last):\n'
                    '  File "' + self.old + '/import-corpus/probe.py", line 42, in probe\n'
                    'ValueError: one geometry unit context\n'},
                'measurement': {'volume': 2.0, 'valid': True},
            }],
        }
        self.candidate = copy.deepcopy(self.baseline)
        self.candidate['results'][0]['occt']['stderr'] = self.baseline['results'][0]['occt']['stderr'].replace(self.old, self.new)
        self.candidate['results'][0]['native']['seconds'] = 9.0

    def compare(self):
        return audit.compare_reports(self.baseline, self.candidate, self.old, self.new, 1)

    def test_only_explicit_root_and_runtime_are_ignored(self):
        self.assertEqual(self.compare()['root_only_case_ids'], ['case'])
        self.assertIn(self.old, self.baseline['results'][0]['occt']['stderr'])
        self.assertIn(self.new, self.candidate['results'][0]['occt']['stderr'])

    def test_unchanged_report(self):
        self.candidate = copy.deepcopy(self.baseline)
        self.new = self.old
        self.assertEqual(self.compare()['root_only_case_ids'], [])

    def test_error_type_message_line_and_relative_path_remain_strict(self):
        original = self.candidate['results'][0]['occt']['stderr']
        for old, new in [('ValueError', 'TypeError'), ('unit context', 'unit contexts'),
                         ('line 42', 'line 43'), ('probe.py', 'other.py'),
                         ('in probe', 'in other')]:
            with self.subTest(old=old):
                self.candidate['results'][0]['occt']['stderr'] = original.replace(old, new)
                with self.assertRaises(ValueError):
                    self.compare()

    def test_other_text_fields_are_not_dropped(self):
        for key in ('stdout', 'new_field'):
            with self.subTest(key=key):
                self.candidate['results'][0]['occt'][key] = 'unexpected'
                with self.assertRaises(ValueError):
                    self.compare()
                del self.candidate['results'][0]['occt'][key]

    def test_numeric_geometry_status_validity_and_timing_other_than_seconds_strict(self):
        for field, value in [('volume', 2.000000000001), ('valid', False),
                             ('faces', 8), ('elapsed_seconds', 5)]:
            with self.subTest(field=field):
                self.candidate['results'][0]['measurement'][field] = value
                with self.assertRaises(ValueError):
                    self.compare()
                self.candidate = copy.deepcopy(self.baseline)
                self.candidate['results'][0]['occt']['stderr'] = self.candidate['results'][0]['occt']['stderr'].replace(self.old, self.new)
        self.candidate['results'][0]['native']['status'] = 'error'
        with self.assertRaises(ValueError):
            self.compare()

    def test_external_paths_and_prefix_collisions_remain_strict(self):
        for path in ('/another/project', self.new + '-other', '/prefix' + self.new):
            with self.subTest(path=path):
                self.candidate['results'][0]['occt']['stderr'] = self.baseline['results'][0]['occt']['stderr'].replace(self.old, path)
                with self.assertRaises(ValueError):
                    self.compare()

    def test_root_with_regex_characters(self):
        self.assertEqual(
            audit.stable('File "/tmp/a[1].x/relative.py"', audit.root_pattern('/tmp/a[1].x')),
            'File "<WORKTREE_ROOT>/relative.py"')
        self.assertEqual(audit.stable('/tmp/ab/file', audit.root_pattern('/tmp/a')), '/tmp/ab/file')

    def test_identity_duplicates_counts_and_summary_remain_strict(self):
        for mutate in (
            lambda c: c['results'][0].update(id='other'),
            lambda c: c['results'].append(copy.deepcopy(c['results'][0])),
            lambda c: c['results'].clear(),
            lambda c: c['summary'].update(total=2),
        ):
            with self.subTest(mutate=mutate):
                self.candidate = copy.deepcopy(self.baseline)
                mutate(self.candidate)
                with self.assertRaises(ValueError):
                    self.compare()

    def test_provenance_remains_strict(self):
        for key in audit.PROVENANCE_KEYS:
            with self.subTest(key=key):
                self.candidate['provenance'][key] = 2
                with self.assertRaises(ValueError):
                    self.compare()
                self.candidate['provenance'][key] = 1

    def test_invalid_root_or_marker_fails_closed(self):
        for root in ('/', 'relative', '/tmp/../project'):
            with self.subTest(root=root), self.assertRaises(ValueError):
                audit.root_pattern(root)
        with self.assertRaises(ValueError):
            audit.stable(audit.ROOT_TOKEN)

    def test_cli_writes_raw_hashes_and_keeps_inputs_unchanged(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            before, after, receipt = [root / name for name in ('before.json', 'after.json', 'audit.json')]
            before.write_text(json.dumps(self.baseline))
            after.write_text(json.dumps(self.candidate))
            raw = before.read_bytes(), after.read_bytes()
            subprocess.run([
                sys.executable, str(Path(audit.__file__)), str(before), str(after),
                '--baseline-root', self.old, '--candidate-root', self.new,
                '--expected-cases', '1', '--output', str(receipt),
            ], check=True, capture_output=True)
            result = json.loads(receipt.read_text())
            self.assertEqual(result['baseline_sha256'], audit.hashlib.sha256(raw[0]).hexdigest())
            self.assertEqual(result['candidate_sha256'], audit.hashlib.sha256(raw[1]).hexdigest())
            self.assertEqual(raw, (before.read_bytes(), after.read_bytes()))


if __name__ == '__main__':
    unittest.main()
