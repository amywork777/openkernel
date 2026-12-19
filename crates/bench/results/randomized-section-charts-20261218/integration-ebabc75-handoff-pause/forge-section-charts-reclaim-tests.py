from pathlib import Path
import fcntl,hashlib,json,os,re,shutil,subprocess
root=Path('/tmp/openkernel-fillet-section-charts');out=root/'.referee/section-charts-validation';meta=json.loads((out/'integration.json').read_text());dest=out/'completed-test-cache-reclaim.json';assert not dest.exists()
r=dict(source=meta['candidate'],reason='Remove only completed test executables from this successful owned source-gate run; retain logs, libraries, frozen probes and all geometry evidence.',files=[],status='waiting')
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 print('WAITING FOR SHARED CARGO LOCK',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['candidate']
 report=json.loads((out/'source-gates.json').read_text());assert report['status']=='pass' and report['source']==meta
 log=out/'source-gates.log';s=log.read_text();assert 'FULL SOURCE GATES PASSED' in s and 'test result: FAILED' not in s
 r['log_sha256']=sha(log);r['free_GiB_before']=shutil.disk_usage(root).free/1024**3
 cache=Path('/tmp/openkernel-general-carriers/.referee/target-next-fans/release/deps');assert cache.is_dir() and not cache.is_symlink()
 files={Path(x) if x.startswith('/') else root/x for x in re.findall(r'Running (?:unittests|tests/[^ ]+) [^\n]*?\(([^)]+)\)',s)}
 for p in sorted(files):
  if p.parent!=cache or not p.exists() or not p.is_file() or p.suffix:continue
  assert not p.is_symlink() and os.access(p,os.X_OK)
  r['files'].append(dict(path=str(p),bytes=p.stat().st_size,sha256=sha(p)))
 assert len(r['files'])>150,'Unexpected test log inventory'
 check=subprocess.run(['lsof','-t','+D',str(cache)],text=True,capture_output=True)
 assert check.returncode==1 and not check.stdout.strip() and not check.stderr.strip(),'Owned build cache in use; do not delete'
 r['status']='verified';dest.write_text(json.dumps(r,indent=2)+'\n')
 for item in r['files']:
  p=Path(item['path']);assert sha(p)==item['sha256'];p.unlink()
 r['status']='complete';r['free_GiB_after']=shutil.disk_usage(root).free/1024**3;dest.write_text(json.dumps(r,indent=2)+'\n')
 print('RECLAIMED',len(r['files']),'completed test executables; free GiB',r['free_GiB_after'],flush=True)
