from pathlib import Path
import subprocess,json,hashlib,shutil,re
root=Path('/tmp/openkernel-fan-transition-rebased');osroot=str(root)
def cmd(*args):return subprocess.check_output(args,cwd=root,text=True).strip()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
subprocess.run(['python3','/tmp/forge-transition-rebased-summarize.py'],cwd=root,check=True,stdout=subprocess.DEVNULL)
summary=json.loads((root/'.referee/transition-summary.json').read_text());meta=summary['metadata'];info=meta['validation']
assert cmd('git','rev-parse','HEAD')==info['candidate']
assert not cmd('git','status','--porcelain','--untracked-files=no')
subprocess.run(['git','fetch','origin'],cwd=root,check=True)
assert cmd('git','rev-parse','origin/main')==info['base'],'Remote main advanced; do not publish stale evidence'
assert summary['fresh-mixed']['candidate']['passed']>summary['fresh-mixed']['baseline']['passed'], 'No independent mixed confirmation gain'
gates=Path('/tmp/forge-transition-rebased-source-gates.log').read_text();assert gates.endswith('FULL SOURCE GATES PASSED\n')
test_count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',gates)));assert test_count>=1142
controls=root/'.referee/transition-controls';assert json.loads((controls/'build-info.json').read_text())==info
frozen=json.loads((controls/'frozen-binaries.json').read_text());assert all(sha(v['path'])==v['sha256'] for v in frozen.values())
for phase in ['geometry','imports']:assert 'PRIOR CONTROL REPLAY PASSED '+phase in Path('/tmp/forge-transition-rebased-job-controls-'+phase+'.log').read_text()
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
receipt=root/'crates/bench/results/randomized-transition-fans-20261217'

# Preserve the first genuinely unopened confirmation separately from replay
# after a pure integration rebase. The algorithm was never retuned.
original=Path('/tmp/openkernel-fan-transition')
proof=root/'.referee/transition-rebase-equivalence.json'
assert proof.exists()
equivalence=json.loads(proof.read_text())
for f,expected in equivalence['files'].items():assert sha(root/f)==expected
shutil.copy2(proof,receipt/'rebase-equivalence.json')
shutil.copy2(original/'.referee/transition-summary.json',receipt/'pre-rebase-summary.json')
shutil.copy2(original/'.referee/transition-binaries/binaries.json',receipt/'pre-rebase-binaries.json')
shutil.copy2('/tmp/forge-transition-source-gates.log',receipt/'pre-rebase-source-gates.log')
for phase in ['fresh-mixed','fresh-convex']:
 for p in (original/'.referee'/('transition-'+phase)).glob('results-*.json'):
  shutil.copy2(p,receipt/('pre-rebase-'+phase+'-'+p.name))

shutil.copy2(root/'.referee/transition-summary.json',receipt/'summary.json')
shutil.copy2(root/'.referee/transition-binaries/binaries.json',receipt/'binaries.json')
shutil.copy2('/tmp/forge-transition-rebased-source-gates.log',receipt/'source-gates.log')
shutil.copy2('/tmp/forge-transition-rebased-validation-base.json',receipt/'validation-base.json')
for phase in ['discovery','confirmation','prior-scoped','prior-earlier','round2','previous-mixed','previous-convex','fresh-mixed','fresh-convex']:
 for p in (root/'.referee'/('transition-'+phase)).glob('results-*.json'):shutil.copy2(p,receipt/(phase+'-'+p.name))
for p in controls.glob('*'):
 if p.is_file() and p.suffix in ['.json','.py','.rs','.toml']:shutil.copy2(p,receipt/('controls-'+p.name))
for key in ['import','baseline-import']:shutil.copy2(controls/key/'results.json',receipt/('controls-'+key+'-results.json'))
for name in ['gates','freeze','controls','evaluate','prior','fresh','summarize','publish']:
 shutil.copy2('/tmp/forge-transition-rebased-'+name+'.py',receipt/('audit-'+name+'.py'))
(receipt/'source.patch').write_text(cmd('git','diff',info['base'],info['candidate'],'--','crates/model/src/blend/network.rs','crates/model/src/blend/network/split.rs','crates/model/src/blend/network/split/transition.rs','crates/model/tests/reversed_centre_transition.rs','crates/model/tests/fixtures/reversed_centre_cones.txt')+'\n')
def rate(phase,key):
 d=summary[phase][key];return str(d['passed'])+'/'+str(d['total'])+' ('+str(d['source_valid'])+' valid sources)'
text='Checked isolated centre topology transitions\n\n'
text+='A reversed projection is not accepted as a reversed guide. A single isolated edge collision is bracketed in radius, both incoming signed roots must reach the same four-support event, and new endpoint roots are followed out of that event under the four local support inequalities. Only then is old adjacency AB replaced by CD. Both original endpoints must be isolated trivalent cells; coupled collisions, G1 endpoint events, unresolved roots, invalid incidence and ambiguous oriented cycles still reject. A different existing edge between the same two supports is permitted only as a separate graph component, not as a duplicate local edge.\n\n'
text+='The collision connector extent is the sum of its endpoint distances from the independently checked common event. Other existing continuation checks and fitting budgets are unchanged. The consumed original edge is recorded as deleted, not made an ancestor of the new opposite-support edge. Regression tests cover the already opened conical discovery case and signed continuation with a fourth-wall rejection.\n\n'
for phase in ['discovery','confirmation','prior-scoped','prior-earlier','round2','previous-mixed','previous-convex','fresh-mixed','fresh-convex']:
 text+=phase+': baseline '+rate(phase,'baseline')+', candidate '+rate(phase,'candidate')+'. Gains '+str(summary[phase]['gains'])+'. No previously passing case lost.\n'
text+='\nThe first untouched confirmation ran on 27dfd4b before main advanced. It improved mixed cases from 8/24 to 9/24 (23 valid sources, one source failure retained), with convex controls unchanged at 11/12 (one timeout retained on both sides). Main then advanced to a827715. The three candidate commits were rebased without solver edits; byte-identical model-file hashes are preserved. Full gates, controls and all paired randomized cases were rerun on that integration, and the first confirmation results are archived separately rather than replaced.\n'
text+='\nAll old randomized cases are regression evidence. The new mixed and convex sets were frozen before investigation and remained unopened until the candidate was frozen and all prior controls passed. Every source failure and blend/mesh/exchange rejection is retained. No resampling, tolerance relaxation or post-opening tuning. The preserved first-run randomized baseline is a22c2a1. All post-rebase randomized, geometry and imported Boolean controls use the fresh integration base '+info['base']+'.\n\n'
text+=str(test_count)+' Rust tests, formatting, both strict Clippy modes and release build passed. Sixty native/XT/STEP/OCCT controls passed. All 72 imported Boolean result fields exactly match a fresh integration baseline. Frozen binary and exchange hashes are preserved in raw reports. These finite sampled checks do not establish arbitrary-support solving or independent reference-fillet parity.\n'
(receipt/'VALIDATION.md').write_text(text)

manifest={str(p.relative_to(receipt)):sha(p) for p in receipt.rglob('*') if p.is_file() and p.name!='evidence-sha256.json'}
(receipt/'evidence-sha256.json').write_text(json.dumps(manifest,indent=2)+'\n')
subprocess.run(['git','add',str(receipt)],cwd=root,check=True)
subprocess.run(['git','commit','-m','Record checked centre collision transitions and independent confirmation'],cwd=root,check=True)
head=cmd('git','rev-parse','HEAD')
assert cmd('git','rev-parse','HEAD^')==info['candidate']
subprocess.run(['git','push','origin','HEAD:main'],cwd=root,check=True)
remote=cmd('git','ls-remote','origin','refs/heads/main').split()[0];assert remote==head
assert not cmd('git','status','--porcelain')
(root/'.referee/transition-publication.json').write_text(json.dumps(dict(pushed=head,base=info['base'],source=info['candidate']),indent=2)+'\n')
print('PUSHED REMOTE VERIFIED',head,flush=True)
