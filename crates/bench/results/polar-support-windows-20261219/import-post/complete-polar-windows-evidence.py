"""Complete the receipt, retaining raw failures and exact replay artifacts."""
from pathlib import Path
import gzip
import hashlib
import json
import shutil
import subprocess

root = Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
base = root / '.referee/takeover'
out = base / 'combined'
destination = root / 'crates/bench/results/polar-support-windows-20261219'
post = destination / 'import-post'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def copy(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(source, target)


status = json.loads(Path('/tmp/forge-polar-windows-import-post-status.json').read_text())
assert status['state'] == 'passed'
assert status['harness_commit'] == '290af7ae3fbb0022429827bcbefc3e8dc435b735'
audit = json.loads((out / 'paired-replay-audit.json').read_text())
assert audit['case_count'] == 512 and not audit['changed_case_ids']
assert audit['all_case_fields_identical_except_runtime_and_worktree_root']
assert audit['baseline_sha256'] == sha(base / 'baseline-512.json')
assert audit['candidate_sha256'] == sha(out / 'candidate-512.json')
controls = json.loads((out / 'faceted-fresh/results.json').read_text())
assert len(controls) == 32
assert all(
    row['occt']['valid'] and row['occt']['solids'] == 1 and row['occt']['faces'] == 8
    and row['native_relative_error'] < 1e-10 and row['relative_error'] < 1e-10
    for row in controls
)
subprocess.run(['python3', '/tmp/collect-polar-windows-receipt.py'], cwd=root, check=True)

for name in [
    'paired-replay-audit.json', 'faceted-rebased-controls.py',
    'faceted-rebased-registration.json', 'preparation.json', 'faceted-referee.py',
]:
    copy(out / name, post / name)
copy(root / 'import-corpus/audit_replay.py', post / 'audit_replay.py')
copy(root / 'import-corpus/test_audit_replay.py', post / 'test_audit_replay.py')
copy(base / 'replay.py', post / 'replay.py')
copy(base / 'cargo.py', post / 'cargo.py')
copy(base / 'mesh-probe/src/main.rs', post / 'mesh-probe-src/main.rs')
copy(base / 'mesh-probe/Cargo.toml', post / 'mesh-probe-src/Cargo.toml')
copy(base / 'mesh-probe/Cargo.lock', post / 'mesh-probe-src/Cargo.lock')
copy(out / 'ftc08-work/.referee/takeover/ftc08-faceted.step', post / 'ftc08-faceted.step')

raw_candidate = (out / 'candidate-512.json').read_bytes()
(post / 'candidate-512.json.gz').write_bytes(gzip.compress(raw_candidate, mtime=0))
assert gzip.decompress((post / 'candidate-512.json.gz').read_bytes()) == raw_candidate

for path in (out / 'faceted-fresh').glob('*'):
    if path.is_file():
        copy(path, post / 'registered32' / path.name)
assert len(list((post / 'registered32').glob('*.step'))) == 64
assert len(list((post / 'registered32').glob('*.native.log'))) == 32

for path in (out / 'root-path-audit-retry').iterdir():
    if path.is_file():
        copy(path, post / 'excluded-raw-path-failure' / path.name)
for path in [
    Path('/tmp/forge-polar-windows-resume-post.py'),
    Path('/tmp/forge-polar-windows-resume-post.log'),
    Path('/tmp/forge-polar-root-audit-tests.log'),
    Path('/tmp/complete-polar-windows-evidence.py'),
]:
    copy(path, post / path.name)

raw_polar = root / '.referee/polar-support-windows-final'
for path in raw_polar.iterdir():
    if path.suffix in ('.step', '.x_t'):
        copy(path, destination / 'candidate-artifacts' / path.name)

landed = root / 'crates/bench/results/import-facets-20261219'
baseline = landed / 'baseline-512.json.gz'
assert hashlib.sha256(gzip.decompress(baseline.read_bytes())).hexdigest() == audit['baseline_sha256']
references = {
    'baseline_report': {
        'path': str(baseline.relative_to(root)),
        'compressed_sha256': sha(baseline),
        'raw_sha256': audit['baseline_sha256'],
    },
}
for name in ['tess-audit.json', 'faceted-fresh-registration.json']:
    path = landed / name
    assert path.read_bytes() == (base / name).read_bytes()
    references[name] = {'path': str(path.relative_to(root)), 'sha256': sha(path)}
(post / 'landed-reference-artifacts.json').write_text(json.dumps(references, indent=2) + '\n')

report_path = destination / 'validation.json'
report = json.loads(report_path.read_text())
report.update(
    audit_harness_commit=status['harness_commit'],
    audit_harness_tests_passed=33,
    paired_replay_audit='import-post/paired-replay-audit.json',
    paired_replay_case_count=512,
    paired_replay_changed_case_ids=audit['changed_case_ids'],
    paired_replay_root_only_case_ids=audit['root_only_case_ids'],
    evidence_manifest='evidence-sha256.json',
    import_post_continuation_driver='import-post/forge-polar-windows-resume-post.py',
    import_post_continuation_driver_sha256=sha(Path('/tmp/forge-polar-windows-resume-post.py')),
    registered32_note='Same previously opened registered controls rebuilt and rerun, not fresh holdout evidence.',
    log_review={
        'batches': 40,
        'source_guards_passed': True,
        'failed_commands': 0,
        'rust_ignored': 0,
        'python_skipped': 2,
        'wheel_built_and_installed': True,
        'inherited_negative_occt_controls':
            'guided-hood, adjacent-g1-fill and g2-face-bridge still miss sampled reference budgets. Preserved expected control outcomes, not new geometry equivalence claims.',
        'rust_scope':
            'Exact 33 inherited/current commands retained: workspace tests excluding model, model lib/doc and enumerated integration targets. Counts describe executed tests, not every conceivable target.',
    },
)
report['excluded_attempts'].append(
    'Initial paired raw-text audit rejected identical traceback text because the absolute worktree root changed. Original failure, script, raw reports and hashes retained. Amy authorized explicit root-only normalization, committed independently as 290af7a. Rerun differs only in that root and existing runtime exclusion; no error, geometry, tolerance, summary or identity differences. Remaining post-checks rerun under explicit parent/source and three-file harness-only guards.'
)
report_path.write_text(json.dumps(report, indent=2) + '\n')

with (destination / 'README.md').open('a') as handle:
    handle.write(
        '\nAudit harness follow-up. The first raw-text paired audit failed only because an otherwise identical traceback named a different worktree. '
        'The original failure and unmodified reports are retained. Amy authorized normalizing only explicitly supplied worktree roots; '
        'general harness commit 290af7a adds strict negative controls. All 33 import harness/OCCT tests passed. '
        'The paired 512-case audit and remaining FTC08/native/OCP/32 registered controls passed. '
        'The 33 production-source batches ran at 857a300; subsequent commit 290af7a changes only the audit, its tests and documentation, '
        'verified by an explicit three-file diff guard. No production or tolerance changes followed the gates. '
        'Raw report hashes and the one root-only case are in import-post/paired-replay-audit.json. '
        'The same previously opened 32 controls were rerun, not promoted to fresh holdouts. '
        'Prior guided-hood, adjacent-g1-fill and g2-face-bridge OCCT sampled-budget misses remain documented negative controls. '
        'Two optional Python tests remain skipped. See evidence-sha256.json for every preserved receipt file.\n'
    )
manifest_path = destination / 'evidence-sha256.json'
manifest = {
    str(path.relative_to(destination)): sha(path)
    for path in sorted(destination.rglob('*')) if path.is_file() and path != manifest_path
}
manifest_path.write_text(json.dumps(manifest, indent=2) + '\n')
assert all(sha(destination / name) == digest for name, digest in manifest.items())
print(json.dumps({
    'evidence_files': len(manifest), 'paired_cases': 512, 'registered_controls': len(controls),
    'source': report['source'], 'harness': report['harness_only_commit'],
    'rust_tests': report['rust_tests'], 'python_passed': report['python_passed'],
    'maxima': report['maxima'],
}, indent=2))
