from pathlib import Path
import subprocess,json,hashlib,shutil,re
root=Path('/tmp/openkernel-fan-round2');osroot=str(root)
def cmd(*args):return subprocess.check_output(args,cwd=root,text=True).strip()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
subprocess.run(['python3','/tmp/forge-fan2-summarize.py'],cwd=root,check=True,stdout=subprocess.DEVNULL)
summary=json.loads((root/'.referee/fan2-summary.json').read_text());meta=summary['metadata'];info=meta['validation']
assert cmd('git','rev-parse','HEAD')==info['candidate']
assert not cmd('git','status','--porcelain','--untracked-files=no')
subprocess.run(['git','fetch','origin'],cwd=root,check=True)
assert cmd('git','rev-parse','origin/main')==info['base'],'Remote main advanced; do not publish stale evidence'
assert summary['fresh']['candidate']['passed']>summary['fresh']['baseline']['passed']
gates=Path('/tmp/forge-fan2-source-gates.log').read_text();assert gates.endswith('FULL SOURCE GATES PASSED\n')
assert sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',gates)))==1140
controls=root/'.referee/fan2-controls';assert json.loads((controls/'build-info.json').read_text())==info
frozen=json.loads((controls/'frozen-binaries.json').read_text());assert all(sha(v['path'])==v['sha256'] for v in frozen.values())
for phase in ['geometry','imports']:assert 'PRIOR CONTROL REPLAY PASSED '+phase in Path('/tmp/forge-fan2-job-controls-'+phase+'.log').read_text()
readbacks=json.loads((controls/'occt-readback.json').read_text())['rows'];assert len(readbacks)==60
for row in readbacks:
 assert row['valid'] and row['solids']==1 and row['relative_difference']<1e-8
 for ext in ['step','xt']:
  p=controls/'exchange'/Path(row['file']).with_suffix('.'+ext).name
  assert sha(p)==row['sha256' if ext=='step' else 'xt_sha256']
def clean(v):
 if isinstance(v,dict):return {k:clean(x) for k,x in v.items() if k not in ['seconds','stdout','stderr']}
 if isinstance(v,list):return [clean(x) for x in v]
 return v
a=json.loads((controls/'import/results.json').read_text())['rows'];b=json.loads((controls/'baseline-import/results.json').read_text())['rows']
assert len(a)==72 and all(r['status']=='pass' for r in a) and clean(a)==clean(b)
receipt=root/'crates/bench/results/randomized-fan-round2-20261217'
shutil.copy2(root/'.referee/fan2-summary.json',receipt/'summary.json')
shutil.copy2(root/'.referee/fan2-binaries/binaries.json',receipt/'binaries.json')
shutil.copy2('/tmp/forge-fan2-source-gates.log',receipt/'source-gates.log')
shutil.copy2('/tmp/forge-fan2-validation-base.json',receipt/'validation-base.json')
for phase in ['discovery','confirmation','prior-scoped','prior-earlier','fresh']:
 for p in (root/'.referee'/('fan2-'+phase)).glob('results-*.json'):shutil.copy2(p,receipt/(phase+'-'+p.name))
for p in controls.glob('*'):
 if p.is_file() and p.suffix in ['.json','.py','.rs','.toml']:shutil.copy2(p,receipt/('controls-'+p.name))
for key in ['import','baseline-import']:shutil.copy2(controls/key/'results.json',receipt/('controls-'+key+'-results.json'))
for name in ['gates','freeze','controls','evaluate','summarize','publish']:
 shutil.copy2('/tmp/forge-fan2-'+name+'.py',receipt/('audit-'+name+'.py'))
(receipt/'source.patch').write_text(cmd('git','diff',info['base'],info['candidate'],'--','crates/model/src/blend/network/split.rs')+'\n')
(receipt/'VALIDATION.md').write_text('''The centre-rail corrector now predicts onto the requested section plane before applying the existing radius-bounded Newton correction. Long axial travel is not mistaken for a large curvature correction. Failed traces refine within a total 4096-station budget. Signed-root, contact, feasibility, endpoint and bidirectional agreement checks are unchanged. A long straight cylinder-pair regression covers three scales and two poses, including rejection of an incorrect endpoint.

The original 24-case discovery set improves from 13 to 15 passes. The three prior 12-case confirmation sets improve from 10 to 11, 10 to 11, and 11 to 12. Their source-valid counts are 11, 11 and 12 respectively. No previously passing case is lost. These are regression sets, not unseen evidence.

The preregistered fresh 24-case set improves from 12 to 13 passes. Convex intersections improve from 10/12 to 11/12, with all twelve sources valid. Mixed-convexity expressions remain 2/12, with nine sources valid. Three source-construction failures, one mesh-invalid output and all blend rejections remain counted. There is no resampling or tuning after opening this set. This is sampled evidence, not arbitrary-support solving or independently constructed reference-fillet parity.

Both binaries are frozen and hashed. The randomized baseline is the explicitly preregistered 517b11e. Source gates and the independent imported-Boolean comparison use the current integration base af137a5. All 1140 Rust tests, formatting, both strict Clippy configurations and release build pass. Sixty prior native/XT/STEP/OCCT controls pass. All 72 imported-Boolean result fields match a freshly built af137a5 baseline exactly. Exchange outputs are checked using unchanged thresholds and their hashes are preserved in raw reports. The candidate was frozen before opening fresh confirmation.\n''')
manifest={str(p.relative_to(receipt)):sha(p) for p in receipt.rglob('*') if p.is_file() and p.name!='evidence-sha256.json'}
(receipt/'evidence-sha256.json').write_text(json.dumps(manifest,indent=2)+'\n')
subprocess.run(['git','add',str(receipt)],cwd=root,check=True)
subprocess.run(['git','commit','-m','Record bounded centre continuation validation and fresh fan holdout'],cwd=root,check=True)
head=cmd('git','rev-parse','HEAD')
assert cmd('git','rev-parse','HEAD^')==info['candidate']
subprocess.run(['git','push','origin','HEAD:main'],cwd=root,check=True)
remote=cmd('git','ls-remote','origin','refs/heads/main').split()[0];assert remote==head
assert not cmd('git','status','--porcelain')
(root/'.referee/fan2-publication.json').write_text(json.dumps(dict(pushed=head,base=info['base'],source=info['candidate']),indent=2)+'\n')
print('PUSHED REMOTE VERIFIED',head,flush=True)
