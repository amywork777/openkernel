"""Can candidate mode pass, and does one bad target stop it? argv: fresh folder, offgrid|rounded, then the
gate's own inputs (closed_path_sheet_offgrid, frozen fixture and prerequisite scratch, or closed_path_sheet_supplement).
STAND-INS, NOT KERNEL RESULTS: the kernel refuses every target. OCCT's rings and the reference's own samples
take the place of smooth targets; the kernel's nine-piece sewn rings take the place of rounded ones."""
import json,os,re,subprocess,sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from writer import HERE,sha
top=Path(sys.argv[1]);gate=sys.argv[2];args=[Path(a).resolve() for a in sys.argv[3:]];top.mkdir(parents=True)
def folder(name,source,change,extra):
 """The real output, linked, with stand-ins for every target and then one change."""
 d=top/name;d.mkdir();put=lambda f,g:((d/f).unlink(missing_ok=True),os.symlink(g,d/f))
 for p in source.iterdir():
  if p.name!='cases.json':os.symlink(p,d/p.name)
 rows=json.loads((source/'cases.json').read_text());targets=[r for r in rows if r['kind']=='target' and r['path' if gate=='offgrid' else 'kind'] in('circle','ellipse','spline','spatial','target')]
 for r in targets:r.pop('error',None);r.update(accepted=True,export_error=None);extra(r['stem'],put)
 change(targets,put,d);(d/'cases.json').write_text(json.dumps(rows));return d
def refuse(t,put,d):t[0].update(accepted=False,error='stand-in refusal')
if gate=='offgrid':
 source,frozen,made=args
 def stand(s,put):
  for x in('Ap214','Ap242'):put(f'{s}-{x}.step',made/'OCCT-ring/ring'/s/f'{s}-{x}.step');put(f'{s}-{x}.f64',made/f'synthetic-profile-{s}.f64')
  put(f'{s}-native.f64',made/f'synthetic-profile-{s}.f64');put(f'{s}-xt.f64',made/f'synthetic-profile-{s}.f64');put(f'{s}.x_t',made/f'synthetic-profile-{s}.f64')
 big=lambda t:next(r['stem'] for r in t if r['scale']==1.)
 def bump(kind):return lambda t,put,d:put(f'{big(t)}-Ap242.step',made/'wrong-OCCT-ring'/kind/big(t)/f'{big(t)}-Ap242.step')
 cases=dict(all_right=(lambda *a:None,0,[216,216]),one_refused=(refuse,1,[210,216]),one_file_with_position_bumps=(bump('wide bumps of 5e-6'),1,[215,216]),one_file_with_normal_bumps=(bump('narrow bumps of 9e-7'),1,[215,216]),one_ap242_really_ap214=(lambda t,put,d:put(f"{big(t)}-Ap242.step",made/'OCCT-ring/ring'/big(t)/f'{big(t)}-Ap214.step'),1,'declares Ap214'))
else:
 source,=args
 def stand(s,put):
  for x in('-native.json','-Ap214.json','-Ap242.json','-xt.json','-Ap214.step','-Ap242.step','.x_t'):put(s+x,source/(s.replace('-whole','-pieces')+x))
 def halves(t,put,d):
  s=next(r['stem'] for r in t if r['scale']==1.)
  for x in('native','Ap214','Ap242','xt'):put(f'{s}-{x}.json',source/f"{s.replace('-whole','-halves')}-{x}.json")
 cases=dict(all_right=(lambda *a:None,0,[48,48]),one_refused=(refuse,1,[42,48]),one_across_the_joints=(halves,1,[44,48]),one_ap242_really_ap214=(lambda t,put,d:put(t[0]['stem']+'-Ap242.step',source/(t[0]['stem'].replace('-whole','-pieces')+'-Ap214.step')),1,'declares Ap214'))
def run(item):
 name,(change,code,want)=item;d=folder(name,source,change,stand);out=top/(name+'-out');cmd=[sys.executable,'-B','-W','error',str(HERE/('candidate_offgrid.py' if gate=='offgrid' else 'rounded_v2.py')),str(d)]
 if gate=='offgrid':
  f=top/(name+'-frozen');f.mkdir();[os.symlink(p,f/p.name) for p in frozen.iterdir() if p.name=='cases.json' or not (d/p.name).exists()];[os.symlink((d/p.name).resolve(),f/p.name) for p in d.iterdir() if p.suffix in('.step','.x_t') and p.name!='cases.json'];cmd.append(str(f))
 r=subprocess.run(cmd+[str(out),'candidate'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True);(top/(name+'.log')).write_text(r.stdout);file=out/('candidate-offgrid.json' if gate=='offgrid' else 'rounded-v2.json')
 got=json.loads(file.read_text())['kernel_targets'] if file.exists() else None;ok=r.returncode==code and (got==want if isinstance(want,list) else got is None and want in r.stdout)
 return dict(case=name,exit_code=r.returncode,stand_in_targets=got,stopped_by=(re.findall(r'AssertionError: (.*)',r.stdout) or [None])[-1] if got is None else None,as_intended=ok,log_sha256=sha(top/(name+'.log')))
with ThreadPoolExecutor(2) as pool:results=list(pool.map(run,cases.items()))
ok=all(r['as_intended'] for r in results);(top/'verdicts.json').write_text(json.dumps(dict(gate=gate,state='passed' if ok else 'failed',note='stand-ins only, no kernel agreement',script_sha256=sha(__file__),results=results),indent=1)+'\n')
for r in results:print('OK ' if r['as_intended'] else 'BAD',gate,r)
print('RESULT',gate,'passed' if ok else 'failed');sys.exit(not ok)
