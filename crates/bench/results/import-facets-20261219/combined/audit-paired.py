"""Compare every replay field except measured runtime, preserving case identity."""
import hashlib
import json
from pathlib import Path
root = Path('.referee/takeover')
out = Path('.referee/takeover/combined')
def stable(value):
    if isinstance(value, dict):
        return {key: stable(item) for key, item in value.items() if key != 'seconds'}
    if isinstance(value, list):
        return [stable(item) for item in value]
    return value
records = {}
for label in ('baseline', 'candidate'):
    path = (out if label == 'candidate' else root) / f'{label}-512.json'
    value = json.loads(path.read_text())
    rows = {row['id']: row for row in value['results']}
    assert len(rows) == len(value['results']) == 512
    records[label] = (value, rows, hashlib.sha256(path.read_bytes()).hexdigest())
b, bm, bh = records['baseline']
c, cm, ch = records['candidate']
assert bm.keys() == cm.keys()
for key in ('manifest_sha256', 'timeout_seconds', 'native_repair_budget_m', 'pipeline_version', 'occt_probe_sha256'):
    assert b['provenance'][key] == c['provenance'][key], key
changed = [key for key in bm if stable(bm[key]) != stable(cm[key])]
assert not changed, changed
receipt = {'case_count': len(bm), 'all_case_fields_identical_except_runtime': True,
           'changed_case_ids': changed, 'lost_matches': 0,
           'baseline_sha256': bh, 'candidate_sha256': ch,
           'baseline_provenance': b['provenance'], 'candidate_provenance': c['provenance'],
           'summary': c['summary'], 'publication': 'local only, release coordination pending'}
(out / 'paired-replay-audit.json').write_text(json.dumps(receipt, indent=2)+'\n')
print(json.dumps(receipt, indent=2))
