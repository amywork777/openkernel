from pathlib import Path
import subprocess,json,hashlib,shutil,re
root=Path('/tmp/openkernel-fan-second-rebased')
def cmd(*args):return subprocess.check_output(args,cwd=root,text=True).strip()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
subprocess.run(['python3','/tmp/forge-second-rebased-summarize.py'],cwd=root,check=True,stdout=subprocess.DEVNULL)
summary=json.loads((root/'.referee/second-summary.json').read_text());meta=summary['metadata'];info=meta['validation']
assert cmd('git','rev-parse','HEAD')==info['candidate']
assert not cmd('git','status','--porcelain','--untracked-files=no')
subprocess.run(['git','fetch','origin','main'],cwd=root,check=True)
assert cmd('git','rev-parse','origin/main')==info['base'],'Remote main advanced; rebase and repeat validation'
assert summary['fresh-mixed']['candidate']['passed']>summary['fresh-mixed']['baseline']['passed'],'No independent mixed confirmation gain'
gates=Path('/tmp/forge-second-rebased-source-gates.log').read_text();assert gates.endswith('FULL SOURCE GATES PASSED\n')
test_count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',gates)));assert test_count>=1151
controls=root/'.referee/second-controls';assert json.loads((controls/'build-info.json').read_text())==info
frozen=json.loads((controls/'frozen-binaries.json').read_text());assert all(sha(v['path'])==v['sha256'] for v in frozen.values())
for phase in ['geometry','imports']:assert 'PRIOR CONTROL REPLAY PASSED '+phase in Path('/tmp/forge-second-rebased-job-controls-'+phase+'.log').read_text()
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
receipt=root/'crates/bench/results/randomized-second-fans-20261217'
assert sha(receipt/'plan.json')==meta['fresh_plan_sha256']==(receipt/'plan.sha256').read_text().split()[0]
shutil.copy2(root/'.referee/second-summary.json',receipt/'summary.json')
shutil.copy2(root/'.referee/second-binaries/binaries.json',receipt/'binaries.json')
shutil.copy2('/tmp/forge-second-rebased-source-gates.log',receipt/'source-gates.log')
shutil.copy2('/tmp/forge-second-rebased-validation-base.json',receipt/'validation-base.json')
for phase in summary:
 if phase=='metadata':continue
 for p in (root/'.referee'/('second-'+phase)).glob('results-*.json'):shutil.copy2(p,receipt/(phase+'-'+p.name))
for p in controls.glob('*'):
 if p.is_file() and p.suffix in ['.json','.py','.rs','.toml']:shutil.copy2(p,receipt/('controls-'+p.name))
for key in ['import','baseline-import']:shutil.copy2(controls/key/'results.json',receipt/('controls-'+key+'-results.json'))
for name in ['gates','freeze','controls','evaluate','prior','fresh','summarize','publish']:
 shutil.copy2('/tmp/forge-second-rebased-'+name+'.py',receipt/('audit-'+name+'.py'))
(receipt/'source.patch').write_text(cmd('git','diff',info['base'],info['candidate'],'--','crates/model')+'\n')
# Preserve the genuinely unopened confirmation, plus the unchanged integration replay.
original=Path('/tmp/openkernel-fan-second')
original_meta=json.loads((original/'.referee/second-binaries/binaries.json').read_text())
original_summary=json.loads((original/'.referee/second-summary.json').read_text())
assert original_summary['fresh-mixed']['candidate']['passed']>original_summary['fresh-mixed']['baseline']['passed']
files=subprocess.check_output(['git','diff','--name-only',original_meta['validation']['base'],original_meta['validation']['candidate'],'--','crates/model'],cwd=original,text=True).splitlines()
assert files
for f in files:assert (original/f).read_bytes()==(root/f).read_bytes(),f
original_receipt=receipt/'original-unopened-confirmation';original_receipt.mkdir(exist_ok=True)
for name in ['second-summary.json','second-binaries/binaries.json']:
 shutil.copy2(original/'.referee'/name,original_receipt/Path(name).name)
for phase in original_summary:
 if phase=='metadata':continue
 for p in (original/'.referee'/('second-'+phase)).glob('results-*.json'):shutil.copy2(p,original_receipt/(phase+'-'+p.name))
(original_receipt/'integration-rebase.json').write_text(json.dumps(dict(original=original_meta['validation'],rebased=info,model_source_byte_identical=files,confirmation_plan_sha256=meta['fresh_plan_sha256']),indent=2)+'\n')
text='Checked sequential centre collisions and generated rolling-rail reconstruction\n\n'
text+='Continue a bounded sequence of isolated four-support collisions, updating trivalent incidence after each event. Detect the earliest sampled signed wall crossing along outgoing roots, including crossings followed by re-entry before the target radius. Incoming roots, full original fan constraints, four-support event residuals, adjacency, and final outgoing paths remain checked. Ambiguous, simultaneous, nontrivalent and unresolved crossings reject. This is not an arbitrary coupled-event solver.\n\n'
text+='A surviving generated rail can become unusable at a separately certified G1 seam after a topology change. A replacement section guide is allowed only for a collapsed generated trim that fails the original 64-station transversality check, with a transition certificate and newly generated primary-roll rail provenance (not an inherited original edge), followed by the existing checked trace, surface, normal, extent and fit checks. User-supplied explicitly trimmed input edges remain ineligible. No tolerance or fit-budget changes.\n\n'
for phase,d in summary.items():
 if phase=='metadata':continue
 text+=phase+': baseline '+str(d['baseline'])+', candidate '+str(d['candidate'])+'. Gains '+str(d['gains'])+'. No previously passing case lost.\n'
text+='\nOnly the new fresh mixed and convex sets are independent confirmation. They were frozen before investigation and first opened on the original candidate and integration base only after solver source, strict gates, all prior randomized comparisons, native/exchange/OCCT controls and exact imported Boolean comparisons passed. Original unopened-confirmation evidence is preserved separately. Main then advanced, so all changed model source files were verified byte-identical after rebase, full gates repeated, and every paired prior and confirmation case and control replayed against the new baseline. The replay is an integration check, not another unopened holdout. The added regression fixture comes from already opened old sets. No post-opening tuning, resampling, guard bypass, tolerance relaxation or fitting-budget increases. Source failures, timeouts and other rejections remain in the denominator.\n\n'
text+=str(test_count)+' Rust tests passed, plus formatting, both strict Clippy modes and a release build. Sixty native/XT/STEP/OCCT controls passed as valid single solids; 72 imported Boolean result records exactly match the fresh integration baseline '+info['base']+'. Raw binary hashes and artifact hashes are archived. Evidence is finite and sampled, not arbitrary-support coverage or independent reference-fillet parity.\n'
(receipt/'VALIDATION.md').write_text(text)
manifest={str(p.relative_to(receipt)):sha(p) for p in receipt.rglob('*') if p.is_file() and p.name!='evidence-sha256.json'}
(receipt/'evidence-sha256.json').write_text(json.dumps(manifest,indent=2)+'\n')
subprocess.run(['git','add',str(receipt)],cwd=root,check=True)
subprocess.run(['git','commit','-m','Record checked sequential fan collision validation'],cwd=root,check=True)
head=cmd('git','rev-parse','HEAD');assert cmd('git','rev-parse','HEAD^')==info['candidate']
subprocess.run(['git','push','origin','HEAD:main'],cwd=root,check=True)
assert cmd('git','ls-remote','origin','refs/heads/main').split()[0]==head
assert not cmd('git','status','--porcelain')
(root/'.referee/second-publication.json').write_text(json.dumps(dict(pushed=head,base=info['base'],source=info['candidate']),indent=2)+'\n')
print('PUSHED REMOTE VERIFIED',head,flush=True)
