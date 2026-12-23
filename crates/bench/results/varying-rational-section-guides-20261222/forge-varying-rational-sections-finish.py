"""Durable finisher: gate on the fully green follow-up, archive, make explicit-path commits. Never pushes."""
import fcntl,hashlib,json,os,re,shutil,signal,subprocess,sys,time,traceback
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');P='/tmp/forge-varying-rational-sections';F=Path(P)/'legacy-followup';out=Path(P)/'finish'
HEAD='9b42ff80741d4a0bd048bb85d80f241b26ab921d';RUN=75595;R='crates/bench/results/varying-rational-section-guides-20261222';E=root/R
T='crates/model/tests/';LOFT='crates/model/src/sheet/lofting.rs';DIAG='crates/bench/examples/diagnose_section_denominator_growth.rs';LEG='crates/bench/examples/legacy_unequal_weight_guides.rs'
CODE=[LOFT]+[T+x+'.rs' for x in('sheet_guided_rational_lofts','sheet_rational_guide_families','sheet_rational_guide_translations','sheet_rational_multiple_guides','sheet_varying_rational_sections','sheet_unequal_weight_guides')]
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest();git=lambda *a:subprocess.check_output(['git',*a],cwd=root,text=True)
pins={p:sha(root/p) for p in CODE+[DIAG,LEG]}
out.mkdir(exist_ok=False)
if os.fork():os._exit(0)
os.setsid();signal.signal(signal.SIGHUP,signal.SIG_IGN)
if os.fork():os._exit(0)
os.dup2(os.open(os.devnull,os.O_RDONLY),0);f=os.open(out/'runner.log',os.O_CREAT|os.O_WRONLY|os.O_APPEND,0o644);os.dup2(f,1);os.dup2(f,2)
rec=dict(label='finish',pid=os.getpid(),runner=__file__,sha256=pins,commits=[])
def save(state,**kw):
 rec.update(state=state,updated=time.strftime('%FT%T%z'),**kw);(out/'status.json').write_text(json.dumps(rec,indent=2)+'\n')
 with open(P+'-progress.json.lock','a') as l:
  fcntl.flock(l,fcntl.LOCK_EX);q=Path(P+'-progress.json');p=json.loads(q.read_text());p['runs']['finish']=rec;p['current']=dict(label='finish',pid=rec['pid'],state=state,runner=__file__);t=Path(P+'-progress.finish.tmp');t.write_text(json.dumps(p,indent=2)+'\n');t.replace(q)
def commit(msg,paths):
 assert not git('diff','--cached','--name-only').strip(),'index not empty'
 git('add','--',*paths);staged=git('diff','--cached','--name-only').split();assert staged and all(any(s==p or s.startswith(p+'/') for p in paths) for s in staged),staged
 git('commit','-q','-m',msg+'\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>');rec['commits'].append([git('rev-parse','HEAD').strip(),msg]);save('committing')
try:
 save('waiting_followup')
 state=lambda:json.loads((F/'status.json').read_text())['state'];t0=time.monotonic()
 while state() not in('complete','blocked'):
  try:os.kill(RUN,0)
  except ProcessLookupError:time.sleep(2);assert state() in('complete','blocked'),'follow-up runner died'
  assert time.monotonic()-t0<12*3600;time.sleep(1)
 s=json.loads((F/'status.json').read_text());assert s['state']=='complete' and s['pid']==RUN and len(s['results'])==6 and all(r['exit_code']==0 for r in s['results']),s.get('error')
 a=(F/'0.log').read_text();ok=len(re.findall(r'^test \S+ \.\.\. ok$',a,re.M));assert ok==42+6+3 and 'FAILED' not in a and ' ignored' in a and not re.search(r'[1-9]\d* ignored',a),ok
 rec['focused_tests_passed']=ok;assert git('rev-parse','HEAD').strip()==HEAD and all(sha(root/p)==h for p,h in pins.items()),'sources changed'
 g=subprocess.run(['/usr/bin/python3',P+'-growth-check.py'],capture_output=True,text=True,timeout=300);(out/'growth-occt.json').write_text(g.stdout);(out/'growth-occt.err').write_text(g.stderr);rec['growth_exit']=g.returncode;assert g.returncode==0
 (E/'logs/followup').mkdir(parents=True);(E/'growth').mkdir()
 for p in list(F.glob('*.log'))+[F/'status.json']:shutil.copy2(p,E/'logs/followup')
 for p in Path(P+'-growth').glob('*.step'):shutil.copy2(p,E/'growth')
 shutil.copy2(F/'3.log',E/'growth/native.log');shutil.copy2(out/'growth-occt.json',E/'growth');shutil.copy2(P+'-growth-check.py',E/'growth/growth-check.py')
 shutil.move(str(root/DIAG),E/'growth/diagnose_section_denominator_growth.rs.frozen');shutil.copy2(__file__,E/Path(__file__).name)
 with open(E/'README.md','a') as f:f.write(Path('/tmp/forge-vrs-readme-tail.md').read_text())
 for d in('candidate','legacy','logs','growth'):
  L=[p for p in sorted((E/d).rglob('*')) if p.is_file()];(E/d/'sha256.txt').write_text(''.join(f'{sha(p)}  {p.relative_to(E/d)}\n' for p in L))
 commit('test: freeze older unequal-weight fixtures and their refusals',[LEG,R+'/legacy/baseline',R+'/legacy/original-tests',R+'/forge-varying-rational-sections-legacy-audit.py'])
 commit('sheet: loft guided sections over an exact common denominator',CODE)
 commit('test: verify varying-denominator guided lofts with original OCCT',[R])
 left=git('status','--porcelain').strip();assert not left,left
 save('complete',head=git('rev-parse','HEAD').strip())
except BaseException as e:save('blocked',error=repr(e));traceback.print_exc()
