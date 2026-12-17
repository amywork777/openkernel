from pathlib import Path
import subprocess,json,hashlib,shutil,re,fcntl
root=Path('/tmp/openkernel-fan-seam-final')
publication_lock=open('/tmp/openkernel-publication-amy.lock','a')
fcntl.flock(publication_lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
if (root/'.referee/INTEGRATION_VALIDATION_HOLD.json').exists():
 raise SystemExit('PUBLICATION HELD: combined wheel/surfacing validation pending; see .referee/INTEGRATION_VALIDATION_HOLD.json')
if (root/'.referee/SHEETS_PUBLICATION_HOLD.json').exists():
 raise SystemExit('PUBLICATION HELD: Sheets revolution 9b78b71 owns the publication window; see .referee/SHEETS_PUBLICATION_HOLD.json')
if (root/'.referee/PUBLICATION_HOLD.json').exists():
 raise SystemExit('PUBLICATION HELD: periodic sweep 5f174c0 must land before further fillet publication; see .referee/PUBLICATION_HOLD.json')
def cmd(*args):return subprocess.check_output(args,cwd=root,text=True).strip()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
subprocess.run(['python3','/tmp/forge-seam-final-summarize.py'],cwd=root,check=True,stdout=subprocess.DEVNULL)
summary=json.loads((root/'.referee/seam-regression-summary.json').read_text());meta=summary['metadata'];info=meta['validation']
assert cmd('git','rev-parse','HEAD')==info['candidate']
assert not cmd('git','status','--porcelain','--untracked-files=no')
subprocess.run(['git','fetch','origin','main'],cwd=root,check=True)
assert cmd('git','rev-parse','origin/main')==info['base'],'Remote main advanced; rebase and repeat validation'
assert summary['fresh-mixed']['candidate']['passed']>summary['fresh-mixed']['baseline']['passed'],'No independent mixed confirmation gain'
gates=Path('/tmp/forge-seam-final-source-gates.log').read_text();assert gates.endswith('FULL SOURCE GATES PASSED\n')
test_count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',gates)));assert test_count>=1151
controls=root/'.referee/seam-regression-controls';assert json.loads((controls/'build-info.json').read_text())==info
frozen=json.loads((controls/'frozen-binaries.json').read_text());assert all(sha(v['path'])==v['sha256'] for v in frozen.values())
for phase in ['geometry','imports']:assert 'PRIOR CONTROL REPLAY PASSED '+phase in Path('/tmp/forge-seam-final-job-controls-'+phase+'.log').read_text()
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
receipt=root/'crates/bench/results/randomized-seam-regression-fans-20261217'
assert sha(receipt/'plan.json')==meta['fresh_plan_sha256']==(receipt/'plan.sha256').read_text().split()[0]
shutil.copy2(root/'.referee/seam-regression-summary.json',receipt/'summary.json')
shutil.copy2(root/'.referee/seam-regression-binaries/binaries.json',receipt/'binaries.json')
shutil.copy2('/tmp/forge-seam-final-source-gates.log',receipt/'source-gates.log')
shutil.copy2('/tmp/forge-seam-final-validation-base.json',receipt/'validation-base.json')
for phase in summary:
 if phase=='metadata':continue
 for p in (root/'.referee'/('seam-regression-'+phase)).glob('results-*.json'):shutil.copy2(p,receipt/(phase+'-'+p.name))
for p in controls.glob('*'):
 if p.is_file() and p.suffix in ['.json','.py','.rs','.toml']:shutil.copy2(p,receipt/('controls-'+p.name))
for key in ['import','baseline-import']:shutil.copy2(controls/key/'results.json',receipt/('controls-'+key+'-results.json'))
for name in ['gates','freeze','controls','evaluate','prior','fresh','summarize','publish']:
 shutil.copy2('/tmp/forge-seam-final-'+name+'.py',receipt/('audit-'+name+'.py'))
(receipt/'source.patch').write_text(cmd('git','diff',info['base'],info['candidate'],'--','crates/model')+'\n')
# Preserve the first failed untouched confirmation, not just successful replays.
original=Path('/tmp/openkernel-fan-remaining')
rejected=receipt/'original-rejected-confirmation';rejected.mkdir(exist_ok=True)
shutil.copy2(original/'.referee/remaining-binaries/binaries.json',rejected/'binaries.json')
shutil.copy2('/tmp/forge-remaining-fans-source-gates.log',rejected/'source-gates.log')
rejected_summary={}
for phase in ['fresh-mixed','fresh-convex']:
 rows=[]
 for artifact in (original/'.referee'/('remaining-'+phase)).glob('results-*.json'):
  shutil.copy2(artifact,rejected/(phase+'-'+artifact.name));rows+=json.loads(artifact.read_text())['rows']
 before={r['id']:r for r in rows if r['binary']=='baseline'};after={r['id']:r for r in rows if r['binary']=='candidate'}
 rejected_summary[phase]=dict(baseline=sum(r['status']=='pass' for r in before.values()),candidate=sum(r['status']=='pass' for r in after.values()),total=len(before),regressions=[i for i in before if before[i]['status']=='pass' and after[i]['status']!='pass'])
assert rejected_summary['fresh-mixed']['regressions']==['remaining-confirmation-07']
(rejected/'summary.json').write_text(json.dumps(rejected_summary,indent=2)+'\n')
(rejected/'README.md').write_text('Original frozen candidate 1ca8622 was rejected despite a net gain, because remaining-confirmation-07 regressed. These cases became development evidence before the new seam-regression plan was frozen. The new candidate preserves an existing carrier whenever a proposed replacement fails complete rolling-contact continuation. No thresholds or per-trace budgets changed. Accepted replacement traces are cached and reused.\n')
shutil.copy2(root/'.referee/rebase-byte-identity.json',receipt/'initial-rebase-byte-identity.json')
shutil.copy2(root/'.referee/seam-final-rebase-byte-identity.json',receipt/'final-rebase-byte-identity.json')
text='Prefer existing carriers unless complete replacement traces are checked\n\n'
text+='Signed endpoint continuation alone did not establish that the straight-section chart remains a normal rolling contact along a generated rail. The rejected candidate replaced one usable carrier and then exhausted continuation on a non-normal contact. The new general rule validates the whole replacement trace before selecting it, otherwise retaining the existing carrier for ordinary fully checked assembly. An accepted trace is cached and reused, without changing tolerances or per-trace work budgets.\n\n'

text+='A primary roll can create a finite trimmed rail whose inverse clamps two distinct displaced endpoint centres to the same boundary even without a topology collision. Rebuild a section guide only for a newly generated primary-roll edge (not an inherited input trim), at a G1 seam, with coincident endpoint inverses, distinct centres and a failed existing 64-station transversality check. Both endpoint centres must independently follow their original signed offset branch or carry an existing checked transition certificate. The existing full-path offset trace, original fan-wall constraints, extent, support-contact, normal and fitting checks remain unchanged. This adds no tolerance or work-budget changes and accepts no arbitrary input NURBS support or explicit input trim.\n\n'
for phase,d in summary.items():
 if phase=='metadata':continue
 text+=phase+': baseline '+str(d['baseline'])+', candidate '+str(d['candidate'])+'. Gains '+str(d['gains'])+'. No previously passing case lost.\n'
text+='\nThe original remaining-fan confirmation was rejected and is archived under original-rejected-confirmation. It is now included among development replays. Only the brand-new seam-regression fresh mixed and convex sets are independent confirmation. They were frozen before investigation and remained unopened until solver source, strict gates, all prior randomized comparisons, native/exchange/OCCT controls and exact imported Boolean comparisons passed. The added regression fixture comes from already opened old sets. No post-opening tuning, resampling, guard bypass, tolerance relaxation or fitting-budget increases. Source failures, timeouts and other rejections remain in the denominator.\n\n'
text+=str(test_count)+' Rust tests passed, plus formatting, both strict Clippy modes and a release build. Sixty native/XT/STEP/OCCT controls passed as valid single solids; 72 imported Boolean result records exactly match the fresh integration baseline '+info['base']+'. Raw binary hashes and artifact hashes are archived. Evidence is finite and sampled, not arbitrary-support coverage or independent reference-fillet parity.\n'
(receipt/'VALIDATION.md').write_text(text)
# Include the complete independently pinned supplemental integration receipt.
supplemental=Path('/tmp/openkernel-fan-revolution-integration/.referee/revolution-integration/validated-supplemental-receipt')
extra=json.loads((supplemental/'surfacing-validation.json').read_text())
assert extra['status']=='pass' and extra['base']==info['base']
assert cmd('git','rev-parse',info['candidate']+'^{tree}')==extra['tree']
assert all(s['returncode']==0 for s in extra['steps']+extra['previous_successful_steps'])
extra_manifest=json.loads((supplemental/'evidence-sha256.json').read_text())
assert all(sha(supplemental/k)==v for k,v in extra_manifest.items())
shutil.copytree(supplemental,receipt/'integration-surfacing')
shutil.copy2(root/'.referee/REGRESSION_HOLD.released.json',receipt/'original-regression-hold-released.json')
manifest={str(p.relative_to(receipt)):sha(p) for p in receipt.rglob('*') if p.is_file() and p.name!='evidence-sha256.json'}
(receipt/'evidence-sha256.json').write_text(json.dumps(manifest,indent=2)+'\n')
with (root/'COORDINATION.md').open('a') as coordination:
 coordination.write('\nKernel checked seam-carrier milestone on source5b23730 atopad10e6a: preserve\nan existing carrier unless the complete replacement rolling-contact trace\npasses unchanged guards; cache accepted traces. General generated-seam\nendpoint continuation and regressions included. Fmt, strict workspace/Python\nClippy,1165 Rust tests,315 rebuilt-wheel Python tests(2skips),60 native/XT/STEP/\nOCCT controls,72 exact fresh-baseline imported Boolean comparisons and all\n264 prior fan cases pass without regressions. Untouched confirmation mixed\n15/24 versus10/24 baseline, convex12/12 unchanged; all source failures and\ntimeouts remain in denominators. Full revolution and prior surfacing controls\npass on a verified identical source tree. Original rejected confirmation and\ncorrected module-path setup attempt retained transparently. Receipt\ncrates/bench/results/randomized-seam-regression-fans-20261217, including\nintegration-surfacing. Finite sampled validation, not arbitrary-support or\nreference-fillet parity. No Onshape. Sheets guided-loft e56eb95 follows this\nagreed fillet-first publication after rebase and full combined validation.\n')
subprocess.run(['git','diff','--check'],cwd=root,check=True)
subprocess.run(['git','add',str(receipt),'COORDINATION.md'],cwd=root,check=True)
subprocess.run(['git','commit','-m','Record independently continued generated seam rail validation','--',str(receipt),'COORDINATION.md'],cwd=root,check=True)
head=cmd('git','rev-parse','HEAD');assert cmd('git','rev-parse','HEAD^')==info['candidate']
if (root/'.referee/INTEGRATION_VALIDATION_HOLD.json').exists():
 raise SystemExit('PUBLICATION HELD: combined wheel/surfacing validation pending; see .referee/INTEGRATION_VALIDATION_HOLD.json')
if (root/'.referee/SHEETS_PUBLICATION_HOLD.json').exists():
 raise SystemExit('PUBLICATION HELD: Sheets revolution 9b78b71 owns the publication window; see .referee/SHEETS_PUBLICATION_HOLD.json')
if (root/'.referee/PUBLICATION_HOLD.json').exists():
 raise SystemExit('PUBLICATION HELD: periodic sweep 5f174c0 must land before further fillet publication; see .referee/PUBLICATION_HOLD.json')
subprocess.run(['git','push','origin','HEAD:main'],cwd=root,check=True)
assert cmd('git','ls-remote','origin','refs/heads/main').split()[0]==head
assert not cmd('git','status','--porcelain')
(root/'.referee/seam-regression-publication.json').write_text(json.dumps(dict(pushed=head,base=info['base'],source=info['candidate']),indent=2)+'\n')
print('PUSHED REMOTE VERIFIED',head,flush=True)
