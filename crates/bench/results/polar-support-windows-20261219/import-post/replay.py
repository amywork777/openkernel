from pathlib import Path
import json
import shutil
import sys
import types
import traceback

root = Path.cwd()
sys.path.insert(0, str(root/'import-corpus'))
import run

directory = root/'.referee/takeover'
cache = directory/'cache'
python = '/Users/amyzhou/Desktop/Code/openkernel/.referee/venv/bin/python'
binary = Path(sys.argv[1]).resolve()
manifest = Path(sys.argv[2]).resolve()
output = Path(sys.argv[3]).resolve()
probe = run.digest(root/'import-corpus/occt_probe.py')
disk_usage = shutil.disk_usage

def guarded_disk(path):
    current = disk_usage(path)
    if current.free <= 20 * 1024**3 + 512 * 1024**2:
        raise RuntimeError('Stopped before another model at disk safety buffer')
    return current

for entry in json.loads(manifest.read_text())['models']:
    report = cache/(entry['id']+'.v2.occt.json')
    healed = cache/(entry['id']+'.v2.healed.step')
    if run.cached_reference(report, healed, entry['sha256'], probe, python) is None:
        for path in (report, healed):
            if path.is_symlink():
                path.unlink()

run.shutil = types.SimpleNamespace(disk_usage=guarded_disk)
run.run(types.SimpleNamespace(manifest=manifest, cache=cache, binary=binary,
                             timeout=60, output=output, occt_python=python, reuse_occt=True))
