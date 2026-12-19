from pathlib import Path
import ast,hashlib,json,subprocess
root=Path('/tmp/openkernel-fillet-section-charts');out=root/'.referee/section-charts-validation'
assert not out.exists();out.mkdir()
base=subprocess.check_output(['git','rev-parse','origin/main'],cwd=root,text=True).strip();source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
assert not subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
receipt=root/'crates/bench/results/randomized-section-charts-20261218'
assert sha(receipt/'plan.json')=='a52d4bc8f2028162cd2addb2df071f2368ffef690eb26be21fcb4aaa7c4ac301'
subprocess.run(['git','merge-base','--is-ancestor',base,source],cwd=root,check=True)
meta=dict(candidate=source,base=base,tree=subprocess.check_output(['git','rev-parse','HEAD^{tree}'],cwd=root,text=True).strip(),fresh_plan_sha256=sha(receipt/'plan.json'),prior_cases=552,fresh_cases=36,publication='Held for Sheets; no publisher in this harness.')
(out/'integration.json').write_text(json.dumps(meta,indent=2)+'\n')
for name in ['gates','reclaim-tests','freeze','controls','evaluate','prior','fresh','summarize','surfacing','sweeps-supplement','remaining']:
 p=Path('/tmp/forge-section-charts-'+name+'.py');ast.parse(p.read_text())
 assert '/tmp/openkernel-fillet-section-chartss' not in p.read_text()
s=Path('/tmp/forge-section-charts-evaluate.py').read_text();tree=ast.parse(s);choice=next(n for n in tree.body if isinstance(n,ast.If) and ast.unparse(n.test)=="phase.startswith('fresh-')")
prior=ast.parse(Path('/tmp/forge-section-charts-prior.py').read_text());loop=next(n for n in prior.body if isinstance(n,ast.For) and ast.unparse(n.target)=='(phase, total)');phases=ast.literal_eval(loop.iter)
seen=[];inputs=[];plans=[]
for phase,total in phases:
 env=dict(root=root,phase=phase,json=json,sha=sha);exec(compile(ast.Module(body=[choice],type_ignores=[]),'preflight-known-prior-plans','exec'),env);cases=env['cases'];assert len(cases)==total
 seen += [(phase,c['id']) for c in cases];plans.append(dict(phase=phase,cases=total,receipt=str(env['receipt'].relative_to(root))))
 for c in cases:
  nums=[c['n'],c['mode'],c['radius']]+c['origin']+c['axis']
  for support in c['supports']:nums += [support['kind']]+support['normal']+support['tangent']+[support['radius'],support['slope']]
  inputs.append(hashlib.sha256(json.dumps(list(map(float,nums)),separators=(',',':')).encode()).hexdigest())
assert len(seen)==len(set(seen))==552 and len(set(inputs))==552
(out/'preflight-plans.json').write_text(json.dumps(dict(prior_cases=552,prior_phases=plans,fresh_evaluated=0,guards='Same prior runner/acceptance guards; only candidate path identifiers and the36 spent post-search cases added. Exact import equality,90s native deadline and scorer unchanged.'),indent=2)+'\n')
import fcntl,os
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX)
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==source
 cargo=Path.home()/'.cargo/bin/cargo'
 inventory=json.loads(subprocess.check_output([str(cargo),'metadata','--format-version','1','--no-deps','--offline'],cwd=root,text=True))
 model=next(p for p in inventory['packages'] if p['name']=='openkernel-model')
 tests=sorted(t['name'] for t in model['targets'] if t['kind']==['test'])
 assert 'section_chart_blends' in tests
 first=json.loads(Path('/tmp/openkernel-fillet-post-search/.referee/post-search-validation/rust-test-partition.json').read_text())['commands'][:6]
 commands=first[:]
 for i in range(0,len(tests),8):
  command=['cargo','test','--locked','--offline','-p','openkernel-model','--all-features','--release']
  for name in tests[i:i+8]:command+=['--test',name]
  commands.append(command)
 commands.append(['cargo','build','--locked','--offline','--workspace','--all-features','--release'])
 manifest=json.loads((root/'crates/bench/results/rational-network-families-20261218/batch-manifest.json').read_text())
 published=[x for group in manifest['model_integration_groups'] for x in group]
 assert set(tests)==set(published)|{'section_chart_blends'}
 (out/'rust-test-partition.json').write_text(json.dumps(dict(source=source,model_integration_targets=tests,commands=commands,proof='Fresh Cargo metadata equals all published rational-network model integration targets plus the new section-chart test, exactly once; all other workspace crates, model lib/doc, strict lints and release workspace build retained.'),indent=2)+'\n')
for p in Path('/tmp').glob('forge-section-charts-*.py'):(out/p.name).write_bytes(p.read_bytes())
print('PINNED',source,'ON',base,'552 prior preflighted;36 fresh unopened; publication held')
