from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import traceback

root = Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
os.chdir(root)
out = root / '.referee/takeover/combined'
base = root / '.referee/takeover'
source = '857a300a35051df5cdc65ad147a6d464b508b16c'
harness = '290af7ae3fbb0022429827bcbefc3e8dc435b735'
status = Path('/tmp/forge-polar-windows-import-post-status.json')
steps = ['rebuild-import', 'rebuild-mesh', 'replay-512']
allowed = ['import-corpus/README.md', 'import-corpus/audit_replay.py', 'import-corpus/test_audit_replay.py']
python = '/Users/amyzhou/Desktop/Code/openkernel/.referee/venv/bin/python'


def git(*args):
    return subprocess.check_output(['git', *args], text=True).strip()


def guard():
    assert git('rev-parse', 'HEAD') == harness
    assert not git('status', '--porcelain')
    assert git('diff', '--name-only', source, harness).splitlines() == allowed
    assert git('rev-parse', harness + '^') == source
    assert shutil.disk_usage(root).free > 20 * 1024**3
    manifest = json.loads(Path('/tmp/forge-polar-windows-manifest.json').read_text())
    combined = json.loads(Path('/tmp/forge-polar-windows-combined-status.json').read_text())
    assert combined['state'] == 'sheets_gates_passed_import_post_required'
    assert combined['source'] == source and combined['completed'] == manifest['batches']


def record(state, **extra):
    status.write_text(json.dumps(dict(
        state=state, source=source, harness_commit=harness, completed=steps,
        continuation='forge-polar-windows-resume-post.py',
        note='Only documented audit harness files changed after production-source gates. No geometry or tolerance change.',
        **extra), indent=2))


def run(name, args, **kwargs):
    guard()
    record('running', step=name)
    with (out / (name + '.log')).open('w') as log:
        subprocess.run(args, stdout=log, stderr=subprocess.STDOUT, check=True, **kwargs)
    guard()
    steps.append(name)


try:
    previous = json.loads(status.read_text())
    assert previous['state'] == 'failed' and previous['completed'] == steps
    guard()
    run('paired-audit', [
        sys.executable, 'import-corpus/audit_replay.py',
        str(base / 'baseline-512.json'), str(out / 'candidate-512.json'),
        '--baseline-root', '/private/tmp/openkernel-import-healing-takeover',
        '--candidate-root', str(root), '--output', str(out / 'paired-replay-audit.json'),
    ])
    work = out / 'ftc08-work'
    (work / '.referee/takeover').mkdir(parents=True, exist_ok=True)
    run('ftc08-probe', [
        str(base / 'mesh-probe/target/release/import-mesh-probe'),
        str(base / 'cache/nist-extra-nist_ftc_08_asme1_ap242-e4-tg.step'),
    ], cwd=work, env=dict(os.environ, FACETED_SOLID='1'))
    referee = (base / 'faceted-referee.py').read_text().replace(
        'p=Path(".referee/takeover/ftc08-faceted.step")',
        'p=Path(".referee/takeover/combined/ftc08-work/.referee/takeover/ftc08-faceted.step")',
    )
    (out / 'faceted-referee.py').write_text(referee)
    run('ftc08-ocp', [python, str(out / 'faceted-referee.py')])
    run('registered32', [python, str(out / 'faceted-rebased-controls.py')])
    fresh = json.loads((out / 'faceted-fresh/results.json').read_text())
    assert len(fresh) == 32
    paths = [
        'target/release/examples/import_corpus',
        '.referee/takeover/mesh-probe/target/release/import-mesh-probe',
    ]
    (out / 'rebuilt-artifacts.json').write_text(json.dumps({
        path: hashlib.sha256((root / path).read_bytes()).hexdigest() for path in paths
    }, indent=2))
    record('passed')
    print('IMPORT_POST_ALL_SEVEN_PASSED_WITH_EXPLICIT_ROOT_NORMALIZATION', flush=True)
except BaseException as error:
    record('failed', error=str(error))
    traceback.print_exc()
    raise
