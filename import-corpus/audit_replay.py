"""Strict paired replay audit, ignoring runtime and explicit worktree roots only."""

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re

PROVENANCE_KEYS = (
    'manifest_sha256', 'timeout_seconds', 'native_repair_budget_m',
    'pipeline_version', 'occt_probe_sha256',
)
ROOT_TOKEN = '<WORKTREE_ROOT>'


def root_pattern(root):
    """Match one explicitly supplied absolute root at path boundaries."""
    path = PurePosixPath(root)
    if not path.is_absolute() or path == PurePosixPath('/') or '..' in path.parts:
        raise ValueError('worktree root must be an absolute non-root path without ..')
    return re.compile(
        r"(?<![\w./-])" + re.escape(str(path)) + r"(?=/|$|[\s'\"),])"
    )


def stable(value, pattern=None):
    if isinstance(value, dict):
        return {key: stable(item, pattern)
                for key, item in value.items() if key != 'seconds'}
    if isinstance(value, list):
        return [stable(item, pattern) for item in value]
    if isinstance(value, str):
        if ROOT_TOKEN in value:
            raise ValueError('reserved worktree-root marker occurs in raw results')
        if pattern is not None:
            return pattern.sub(ROOT_TOKEN, value)
    return value


def compare_reports(baseline, candidate, baseline_root, candidate_root, expected_cases):
    """Do not infer roots from failures or suppress any other result fields."""
    bp, cp = root_pattern(baseline_root), root_pattern(candidate_root)
    rows = []
    for report in (baseline, candidate):
        by_id = {row['id']: row for row in report['results']}
        if len(by_id) != len(report['results']) or len(by_id) != expected_cases:
            raise ValueError('wrong case count or duplicate case IDs')
        rows.append(by_id)
    bm, cm = rows
    if bm.keys() != cm.keys():
        raise ValueError('case identity differs')
    for key in PROVENANCE_KEYS:
        if baseline['provenance'][key] != candidate['provenance'][key]:
            raise ValueError('provenance differs: ' + key)
    if baseline['summary'] != candidate['summary']:
        raise ValueError('summary differs')
    changed = [key for key in bm if stable(bm[key], bp) != stable(cm[key], cp)]
    if changed:
        raise ValueError('case results differ after root-only normalization: ' + repr(changed))
    root_only = [key for key in bm if stable(bm[key]) != stable(cm[key])]
    return {
        'case_count': len(bm),
        'all_case_fields_identical_except_runtime_and_worktree_root': True,
        'changed_case_ids': changed,
        'root_only_case_ids': root_only,
        'lost_matches': 0,
        'normalization': {
            'ignored_field': 'seconds',
            'baseline_worktree_root': baseline_root,
            'candidate_worktree_root': candidate_root,
            'replacement': ROOT_TOKEN,
            'scope': 'string values only, exact root at path boundaries; no other text or numeric changes',
        },
        'baseline_provenance': baseline['provenance'],
        'candidate_provenance': candidate['provenance'],
        'summary': candidate['summary'],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('baseline', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--baseline-root', required=True)
    parser.add_argument('--candidate-root', required=True)
    parser.add_argument('--expected-cases', type=int, default=512)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    raw = [path.read_bytes() for path in (args.baseline, args.candidate)]
    receipt = compare_reports(
        *(json.loads(data) for data in raw),
        args.baseline_root, args.candidate_root, args.expected_cases,
    )
    for name, data in zip(('baseline_sha256', 'candidate_sha256'), raw):
        receipt[name] = hashlib.sha256(data).hexdigest()
    args.output.write_text(json.dumps(receipt, indent=2) + '\n')
    print(json.dumps(receipt, indent=2))


if __name__ == '__main__':
    main()
