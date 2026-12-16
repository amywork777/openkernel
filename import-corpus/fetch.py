"""Fetch pinned public STEP samples to an ignored cache; never extract archives wholesale."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent.parent
LIMIT = 600*1024**2
FLOOR = 10*1024**3


def fetch(url, path):
    temporary = path.with_suffix('.partial')
    try:
        request = urllib.request.Request(url, headers={'User-Agent': 'OpenKernel import corpus'})
        with urllib.request.urlopen(request, timeout=60) as response, temporary.open('wb') as out:
            count = 0
            while True:
                data = response.read(1024**2)
                if not data:
                    break
                count += len(data)
                if count > LIMIT or shutil.disk_usage(path.parent).free-len(data) <= FLOOR:
                    raise ValueError('download size or disk floor exceeded')
                out.write(data)
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


def acquire(entry, cache):
    name = entry['file']
    if Path(name).name != name or not name.lower().endswith(('.step', '.stp')):
        raise ValueError('expected a STEP basename')
    output = cache/name
    expected = entry['sha256']
    if output.exists() and hashlib.sha256(output.read_bytes()).hexdigest() == expected:
        return
    if entry.get('member'):
        archive = cache/(hashlib.sha256(entry['url'].encode()).hexdigest()+'.zip')
        if not archive.exists():
            fetch(entry['url'], archive)
        if hashlib.sha256(archive.read_bytes()).hexdigest() != entry['archive_sha256']:
            raise ValueError('archive checksum mismatch')
        with zipfile.ZipFile(archive) as z:
            info = z.getinfo(entry['member'])
            if info.file_size > 25*1024**2:
                raise ValueError('member exceeds 25 MiB')
            data = z.read(info)
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError('member checksum mismatch')
        output.write_bytes(data)
    else:
        fetch(entry['url'], output)
        if hashlib.sha256(output.read_bytes()).hexdigest() != expected:
            output.unlink()
            raise ValueError('STEP checksum mismatch')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cache', type=Path, default=ROOT/'.referee/import-corpus')
    p.add_argument('--manifest', type=Path, default=ROOT/'import-corpus/manifest.json')
    args = p.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    for entry in json.loads(args.manifest.read_text())['models']:
        if shutil.disk_usage(args.cache).free <= FLOOR+25*1024**2:
            raise SystemExit('10 GiB disk floor reached')
        acquire(entry, args.cache)
        print(entry['id'], 'verified')
