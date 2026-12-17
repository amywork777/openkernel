from pathlib import Path
import subprocess,json,hashlib,shutil,re
root=Path('/tmp/openkernel-fan-coupled')
def cmd(*args):return subprocess.check_output(args,cwd=root,text=True).strip()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
subprocess.run(['python3','/tmp/forge-coupled-summarize.py'],cwd=root,check=True,stdout=subprocess.DEVNULL)
summary=json.loads((root/'.referee/coupled-summary.json').read_text());meta=summary['metadata'];info=meta['validation']
assert cmd('git','rev-parse','HEAD')==info['candidate']
assert not cmd('git','status','--porcelain','--untracked-files=no')
subprocess.run(['git','fetch','origin','main'],cwd=root,check=True)
assert cmd('git','rev-parse','origin/main')==info['base'],'Remote main advanced; rebase and repeat validation'
assert summary['fresh-mixed']['candidate']['passed']>summary['fresh-mixed']['baseline']['passed'],'No independent mixed confirmation gain'
gates=Path('/tmp/forge-coupled-source-gates.log').read_text();assert gates.endswith('FULL SOURCE GATES PASSED\n')
test_count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',gates)));assert test_count>=1151
controls=root/'.referee/coupled-controls';assert json.loads((controls/'build-info.json').read_text())==info
frozen=json.loads((controls/'frozen-binaries.json').read_text());assert all(sha(v['path'])==v['sha256'] for v in frozen.values())
for phase in ['geometry','imports']:assert 'PRIOR CONTROL REPLAY PASSED '+phase in Path('/tmp/forge-coupled-job-controls-'+phase+'.log').read_text()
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
receipt=root/'crates/bench/results/randomized-coupled-fans-20261217'
assert sha(receipt/'plan.json')==meta['fresh_plan_sha256']==(receipt/'plan.sha256').read_text().split()[0]
shutil.copy2(root/'.referee/coupled-summary.json',receipt/'summary.json')
shutil.copy2(root/'.referee/coupled-binaries/binaries.json',receipt/'binaries.json')
shutil.copy2('/tmp/forge-coupled-source-gates.log',receipt/'source-gates.log')
shutil.copy2('/tmp/forge-coupled-validation-base.json',receipt/'validation-base.json')
for phase in summary:
 if phase=='metadata':continue
 for p in (root/'.referee'/('coupled-'+phase)).glob('results-*.json'):shutil.copy2(p,receipt/(phase+'-'+p.name))
for p in controls.glob('*'):
 if p.is_file() and p.suffix in ['.json','.py','.rs','.toml']:shutil.copy2(p,receipt/('controls-'+p.name))
for key in ['import','baseline-import']:shutil.copy2(controls/key/'results.json',receipt/('controls-'+key+'-results.json'))
for name in ['gates','freeze','controls','evaluate','prior','fresh','summarize','publish']:
 shutil.copy2('/tmp/forge-coupled-'+name+'.py',receipt/('audit-'+name+'.py'))
(receipt/'source.patch').write_text(cmd('git','diff',info['base'],info['candidate'],'--','crates/model')+'\n')
text='Checked shared-parent centre transitions and finite seam guides\n\n'
text+='A finite rail can invert two distinct displaced centres to the same domain endpoint. An explicitly trimmed curve already has its own edge interval and is left alone. An untrimmed collapsed guide is reconstructed only through the existing ordered projection and checked offset continuation path, with the same surface residual, normal, extent and fit budgets. A G1 seam at one endpoint no longer hides that collapse.\n\n'
text+='Distinct trivalent offset cells may share a higher-valence source parent with other cells. The transition still requires exactly one consumed branch and the same checked four-support event and adjacency flip. All incident walls of BOTH original source fans now constrain incoming continuation, event feasibility and outgoing continuation, including inactive walls. An unresolved second collision still rejects. This is not a general coupled-event solver.\n\n'
for phase,d in summary.items():
 if phase=='metadata':continue
 text+=phase+': baseline '+str(d['baseline'])+', candidate '+str(d['candidate'])+'. Gains '+str(d['gains'])+'. No previously passing case lost.\n'
text+='\nOnly the new fresh mixed and convex sets are independent confirmation. They were frozen before investigation and remained unopened until solver source, strict gates, all prior randomized comparisons, native/exchange/OCCT controls and exact imported Boolean comparisons passed. Both added regression fixtures come from already opened old sets. No post-opening tuning, resampling, guard bypass, tolerance relaxation or fitting-budget increases. Source failures, timeouts and other rejections remain in the denominator.\n\n'
text+=str(test_count)+' Rust tests passed, plus formatting, both strict Clippy modes and a release build. Sixty native/XT/STEP/OCCT controls passed as valid single solids; 72 imported Boolean result records exactly match the fresh integration baseline '+info['base']+'. Raw binary hashes and artifact hashes are archived. Evidence is finite and sampled, not arbitrary-support coverage or independent reference-fillet parity.\n'
(receipt/'VALIDATION.md').write_text(text)
manifest={str(p.relative_to(receipt)):sha(p) for p in receipt.rglob('*') if p.is_file() and p.name!='evidence-sha256.json'}
(receipt/'evidence-sha256.json').write_text(json.dumps(manifest,indent=2)+'\n')
subprocess.run(['git','add',str(receipt)],cwd=root,check=True)
subprocess.run(['git','commit','-m','Record checked shared-parent fan and seam-guide validation'],cwd=root,check=True)
head=cmd('git','rev-parse','HEAD');assert cmd('git','rev-parse','HEAD^')==info['candidate']
subprocess.run(['git','push','origin','HEAD:main'],cwd=root,check=True)
assert cmd('git','ls-remote','origin','refs/heads/main').split()[0]==head
assert not cmd('git','status','--porcelain')
(root/'.referee/coupled-publication.json').write_text(json.dumps(dict(pushed=head,base=info['base'],source=info['candidate']),indent=2)+'\n')
print('PUSHED REMOTE VERIFIED',head,flush=True)
