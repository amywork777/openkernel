"""Reproducible, process-isolated STEP import corpus runner (stdlib only)."""
import argparse
import hashlib
import json
import math
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def execute(command, timeout):
    started=time.monotonic()
    try:
        p = subprocess.run(command, capture_output=True, text=True, timeout=timeout)
        result = {'status': 'ok' if p.returncode == 0 else 'error',
                  'returncode': p.returncode, 'stderr': p.stderr[-8000:]}
        if p.returncode == 0:
            try:
                result['measurement'] = json.loads(p.stdout)
                if any(part['faults'] for part in result['measurement']['parts']):
                    result['status'] = 'invalid_topology'
            except ValueError:
                result.update(status='invalid_output', stdout=p.stdout[-2000:])
        result['seconds']=time.monotonic()-started
        return result
    except subprocess.TimeoutExpired:
        return {'status': 'timeout', 'seconds': time.monotonic()-started}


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
    weight = 'volume' if volume else 'area'
    total = volume if volume else area
    centre = [math.fsum(p['centre'][i]*p[weight] for p in parts)/total for i in range(3)] if total else None
    centre_ok = centre is not None and math.dist(centre, referee['centre']) <= 1e-7
    counts = {k: sum(p[k] for p in parts) for k in ['faces', 'edges', 'vertices']}
    return {'status': 'match' if volume_ok and area_ok and centre_ok and referee['valid'] else 'mismatch',
            'centre_distance_m': math.dist(centre, referee['centre']) if centre else None,
            'volume_delta_m3': volume-referee['volume'],
            'area_delta_m2': area-referee['area'],
            'topology_delta': {k: counts[k]-referee[k] for k in counts}}


def cached_reference(report, healed, source_hash, probe_hash, interpreter):
    if not report.exists() or not healed.exists():
        return None
    try:
        data = json.loads(report.read_text())
        if (data.get('source_sha256') == source_hash and
                data.get('probe_sha256') == probe_hash and
                data.get('healed_sha256') == digest(healed) and
                data.get('interpreter') == str(Path(interpreter).resolve())):
            return data
    except (ValueError, AttributeError):
        pass
    return None


def run(args):
    entries = json.loads(args.manifest.read_text())['models']
    results = []
    provenance = {'git_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                  'binary_sha256': digest(args.binary), 'manifest_sha256': digest(args.manifest), 'working_tree_dirty': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True).strip()),
                  'timeout_seconds': args.timeout, 'native_repair_budget_m': 1e-7, 'pipeline_version': 3, 'occt_probe_sha256': digest(ROOT/'import-corpus/occt_probe.py')}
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
            row['native_healing'] = execute([str(args.binary), str(path), '--heal'], args.timeout)
            healed = args.cache / (entry['id']+'.v2.healed.step')
            report = args.cache / (entry['id']+'.v2.occt.json')
            command = [args.occt_python, str(ROOT/'import-corpus/occt_probe.py'),
                       str(path), str(healed), str(report)]
            try:
                cached = None
                if args.reuse_occt:
                    cached = cached_reference(report, healed, entry['sha256'],
                                              provenance['occt_probe_sha256'], args.occt_python)
                if cached is None:
                    report.unlink(missing_ok=True)
                    p = subprocess.run(command, capture_output=True, text=True, timeout=args.timeout)
                else:
                    p = subprocess.CompletedProcess(command, 0, '', '')
                if p.returncode or not report.exists():
                    row['occt'] = {'status': 'error', 'stderr': p.stderr[-4000:]}
                else:
                    data = json.loads(report.read_text())
                    if cached is None:
                        data.update(source_sha256=entry['sha256'], probe_sha256=provenance['occt_probe_sha256'],
                                    healed_sha256=digest(healed), interpreter=str(Path(args.occt_python).resolve()))
                        report.write_text(json.dumps(data, indent=2, allow_nan=False)+'\n')
                    row['occt'] = {'status': 'ok', **data}
                    row['occt_cache_reused'] = cached is not None
                    reference = row['occt'].get('reference', row['occt']['original'])
                    row['raw_comparison'] = compare(row['native'], row['occt']['original'])
                    row['raw_native_repair_comparison'] = compare(row['native_healing'], row['occt']['original'])
                    row['comparison'] = compare(row['native'], reference)
                    row['native_repair_comparison'] = compare(row['native_healing'], reference)
                    row['occt_healed_native'] = execute([str(args.binary), str(healed)], args.timeout)
                    row['healed_comparison'] = compare(row['occt_healed_native'], reference)
            except subprocess.TimeoutExpired:
                row['occt'] = {'status': 'timeout'}
        results.append(row)
        args.output.write_text(json.dumps({'provenance': provenance, 'results': results, 'summary': summarize(results)}, indent=2, allow_nan=False)+'\n')
        print(entry['id'], row['native']['status'], row.get('comparison', {}).get('status'), flush=True)


def summarize(rows):
    return {'total': len(rows),
            'mass_matches_lost_by_healing': sum(r.get('comparison', {}).get('status') == 'match' and 'native_healing' in r and r.get('native_repair_comparison', {}).get('status') != 'match' for r in rows),
            'imported_after_native_repair': sum(r['native']['status'] == 'ok' or r.get('native_healing', {}).get('status') == 'ok' for r in rows),
            'mass_match_after_native_repair': sum(r.get('comparison', {}).get('status') == 'match' or r.get('native_repair_comparison', {}).get('status') == 'match' for r in rows),
            'native_repair_imported': sum(r.get('native_healing', {}).get('status') == 'ok' for r in rows),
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
    parser.add_argument('--reuse-occt', action='store_true', help='reuse source/script/interpreter/output-hash-verified local referee results')
    parser.add_argument('--timeout', type=float, default=60)
    parser.add_argument('--output', type=Path, default=ROOT/'import-corpus/results.json')
    run(parser.parse_args())
