"""Reproducible, process-isolated STEP import corpus runner (stdlib only)."""
import argparse
import hashlib
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def execute(command, timeout):
    try:
        p = subprocess.run(command, capture_output=True, text=True, timeout=timeout)
        result = {'status': 'ok' if p.returncode == 0 else 'error',
                  'returncode': p.returncode, 'stderr': p.stderr[-8000:]}
        if p.returncode == 0:
            try:
                result['measurement'] = json.loads(p.stdout)
            except ValueError:
                result.update(status='invalid_output', stdout=p.stdout[-2000:])
        return result
    except subprocess.TimeoutExpired:
        return {'status': 'timeout'}


def compare(native, referee):
    if native['status'] != 'ok':
        return {'status': 'unavailable'}
    parts = native['measurement']['parts']
    if not parts or any(p['volume'] is None or p['faults'] for p in parts):
        return {'status': 'unavailable'}
    volume = sum(p['volume'] for p in parts)
    area = sum(p['area'] for p in parts)
    if not all(math.isfinite(x) for x in [volume, area, referee['volume'], referee['area']]):
        return {'status': 'invalid_measurement'}
    # metres; tolerances fixed before looking at corpus outcomes.
    volume_ok = math.isclose(volume, referee['volume'], rel_tol=1e-5, abs_tol=1e-15)
    area_ok = math.isclose(area, referee['area'], rel_tol=1e-5, abs_tol=1e-12)
    centre = [sum(p['centre'][i]*p['volume'] for p in parts)/volume for i in range(3)] if volume else None
    centre_ok = centre is not None and math.dist(centre, referee['centre']) <= 1e-7
    counts = {k: sum(p[k] for p in parts) for k in ['faces', 'edges', 'vertices']}
    return {'status': 'match' if volume_ok and area_ok and centre_ok and referee['valid'] else 'mismatch',
            'centre_distance_m': math.dist(centre, referee['centre']) if centre else None,
            'volume_delta_m3': volume-referee['volume'],
            'area_delta_m2': area-referee['area'],
            'topology_delta': {k: counts[k]-referee[k] for k in counts}}


def run(args):
    entries = json.loads(args.manifest.read_text())['models']
    results = []
    provenance = {'git_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                  'binary_sha256': digest(args.binary), 'manifest_sha256': digest(args.manifest), 'working_tree_dirty': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True).strip()),
                  'timeout_seconds': args.timeout, 'native_repair_budget_m': 1e-7}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    for entry in entries:
        if shutil.disk_usage(args.cache).free <= 10*1024**3:
            raise RuntimeError('10 GiB disk floor reached')
        path = args.cache / entry['file']
        row = {'id': entry['id'], 'source': entry['source'], 'sha256': entry['sha256']}
        if not path.exists():
            row['native'] = {'status': 'missing'}
        elif digest(path) != entry['sha256']:
            row['native'] = {'status': 'hash_mismatch'}
        else:
            row['native'] = execute([str(args.binary), str(path)], args.timeout)
            row['native_tolerance_repair'] = execute([str(args.binary), str(path), '--heal'], args.timeout)
            healed = args.cache / (entry['id']+'.healed.step')
            report = args.cache / (entry['id']+'.occt.json')
            report.unlink(missing_ok=True)
            command = [args.occt_python, str(ROOT/'import-corpus/occt_probe.py'),
                       str(path), str(healed), str(report)]
            try:
                p = subprocess.run(command, capture_output=True, text=True, timeout=args.timeout)
                if p.returncode or not report.exists():
                    row['occt'] = {'status': 'error', 'stderr': p.stderr[-4000:]}
                else:
                    row['occt'] = {'status': 'ok', **json.loads(report.read_text())}
                    row['comparison'] = compare(row['native'], row['occt']['original'])
                    row['native_repair_comparison'] = compare(row['native_tolerance_repair'], row['occt']['original'])
                    row['occt_healed_native'] = execute([str(args.binary), str(healed)], args.timeout)
                    row['healed_comparison'] = compare(row['occt_healed_native'], row['occt']['original'])
            except subprocess.TimeoutExpired:
                row['occt'] = {'status': 'timeout'}
        results.append(row)
        args.output.write_text(json.dumps({'provenance': provenance, 'results': results, 'summary': summarize(results)}, indent=2, allow_nan=False)+'\n')
        print(entry['id'], row['native']['status'], row.get('comparison', {}).get('status'), flush=True)


def summarize(rows):
    return {'total': len(rows),
            'imported_after_native_repair': sum(r['native']['status'] == 'ok' or r.get('native_tolerance_repair', {}).get('status') == 'ok' for r in rows),
            'mass_match_after_native_repair': sum(r.get('comparison', {}).get('status') == 'match' or r.get('native_repair_comparison', {}).get('status') == 'match' for r in rows),
            'native_repair_imported': sum(r.get('native_tolerance_repair', {}).get('status') == 'ok' for r in rows),
            'native_repair_mass_match': sum(r.get('native_repair_comparison', {}).get('status') == 'match' for r in rows),
            'native_imported': sum(r['native']['status'] == 'ok' for r in rows),
            'native_mass_match': sum(r.get('comparison', {}).get('status') == 'match' for r in rows),
            'occt_healed_imported': sum(r.get('occt_healed_native', {}).get('status') == 'ok' for r in rows),
            'occt_healed_mass_match': sum(r.get('healed_comparison', {}).get('status') == 'match' for r in rows)}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--manifest', type=Path, default=ROOT/'import-corpus/manifest.json')
    parser.add_argument('--cache', type=Path, default=ROOT/'.referee/import-corpus')
    parser.add_argument('--binary', type=Path, default=ROOT/'target/release/examples/import_corpus')
    parser.add_argument('--occt-python', default=sys.executable)
    parser.add_argument('--timeout', type=float, default=60)
    parser.add_argument('--output', type=Path, default=ROOT/'import-corpus/results.json')
    run(parser.parse_args())
