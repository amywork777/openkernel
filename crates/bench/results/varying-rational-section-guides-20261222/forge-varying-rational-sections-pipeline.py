"""One durable pipeline: red gate -> frozen legacy baseline -> guarded candidate -> focused checks -> original OCCT.
Stops at the first unexpected state. Never commits, pushes, retries or edits a test expectation."""
import datetime,fcntl,hashlib,json,os,re,shutil,signal,subprocess,sys,time,traceback
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');P='/tmp/forge-varying-rational-sections'
label='candidate-pipeline';out=Path(P)/label;red=Path(P)/'regression-red';progress=Path(P+'-progress.json')
HEAD='9b42ff80741d4a0bd048bb85d80f241b26ab921d';RED_PID=18846
LOFT='crates/model/src/sheet/lofting.rs';TEST='crates/model/tests/sheet_varying_rational_sections.rs'
FIX='crates/bench/examples/varying_rational_section_guides.rs';LEGFIX='crates/bench/examples/legacy_unequal_weight_guides.rs'
REFUSAL='guided rational sections require proportional aligned weights'
LEGACY='sheet_flared_periodic_multiple_guides sheet_flared_rational_guide_control sheet_periodic_rational_multiple_guides sheet_periodic_multiple_guides sheet_rational_guide_shapes sheet_rational_multiple_guides sheet_unclamped_parameters sheet_rational_guide_translations sheet_rational_guide_families sheet_periodic_lofts sheet_practical_loft sheet_guided_rational_lofts sheet_unpaired_rational_coons'.split()
SUSPECTS={'multiple_guides_still_require_common_weights_and_distinct_valid_crossings','changing_shapes_keep_whole_sections_and_invalid_rational_guides_are_rejected','rational_guide_families_reject_varying_denominators_and_bad_constraints','rational_guides_reject_unrelated_denominators_and_incompatible_constraints'}
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
def check_red(text):
 assert 'could not compile' not in text and not re.search(r'^error(\[|: (?!test failed|\d+ targets? failed))',text,re.M),'red log has a compile error'
 assert re.search(r'test result: FAILED\. 1 passed; 3 failed; 0 ignored',text),'unexpected red counts'
 results=dict(re.findall(r'^test (\w+) \.\.\. (ok|FAILED)$',text,re.M))
 assert results=={'varying_denominators_match_the_closed_form_cartesian_interpolant':'FAILED','periodic_sections_with_different_denominators_keep_their_seam_and_rails':'FAILED','rails_that_miss_varying_sections_or_their_complete_curve_are_rejected':'FAILED','unguided_varying_sections_still_interpolate_homogeneously':'ok'},results
 panics=text.count(' panicked at ');assert panics==3 and text.count('value: Unsupported("'+REFUSAL+'")')==3,'a red failure is not the exact refusal'
 return results
def failing(text):
 names=set(re.findall(r'^test (\S+) \.\.\. FAILED$',text,re.M));ok=len(re.findall(r'^test \S+ \.\.\. ok$',text,re.M));return names,ok
if __name__=='__main__':
 pins={k:sha(v) for k,v in dict(red_test=root/TEST,original_lofting=root/LOFT,fixture=root/FIX,candidate_lofting=P+'-lofting.rs',candidate_test=P+'-regression2.rs',legacy_fixture=P+'-legacy-fixture.rs',referee=P+'-referee.py',legacy_audit=P+'-legacy-audit.py',pipeline=__file__).items()}
 out.mkdir(exist_ok=False) # exclusive label: a second runner cannot start
 if os.fork():os._exit(0)
 os.setsid();signal.signal(signal.SIGHUP,signal.SIG_IGN)
 if os.fork():os._exit(0)
 os.dup2(os.open(os.devnull,os.O_RDONLY),0);f=os.open(out/'runner.log',os.O_CREAT|os.O_WRONLY|os.O_APPEND,0o644);os.dup2(f,1);os.dup2(f,2)
 now=lambda:datetime.datetime.now().astimezone().isoformat();free=lambda:shutil.disk_usage(root).free
 git=lambda *a:subprocess.check_output(['git',*a],cwd=root,text=True)
 rec=dict(label=label,pid=os.getpid(),runner=__file__,started=now(),log_dir=str(out),publication_allowed=False,sha256=pins,steps=[])
 env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
 def save(state,**kw):
  rec.update(state=state,updated=now(),free_bytes=free(),**kw);(out/'status.json').write_text(json.dumps(rec,indent=2)+'\n')
  with open(str(progress)+'.lock','a') as l:
   fcntl.flock(l,fcntl.LOCK_EX);p=json.loads(progress.read_text());p.setdefault('runs',{})[label]=rec;p['current']=dict(label=label,pid=rec['pid'],state=state,runner=__file__,status=str(out/'status.json'))
   t=Path(str(progress)+'.pipeline.tmp');t.write_text(json.dumps(p,indent=2)+'\n');t.replace(progress)
 def tree(expected):
  assert git('rev-parse','HEAD').strip()==HEAD,'HEAD moved'
  got=sorted(git('status','--porcelain','--untracked-files=all').splitlines());assert got==sorted(expected),got
 def start(name,cmd):
  e=dict(name=name,command=cmd,log=str(out/(name+'.log')),started=now());rec['steps'].append(e);save('running:'+name)
  with open(e['log'],'w') as f:return e,subprocess.Popen(cmd,cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=f,stderr=subprocess.STDOUT,start_new_session=True),time.monotonic()
 def finish(job,expected,timeout):
  e,p,t=job
  while p.poll() is None:
   if free()<=15*1024**3+512*1024**2 or time.monotonic()-t>timeout:
    os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError(e['name']+': disk guard or timeout')
   time.sleep(.5)
  e.update(exit_code=p.returncode,seconds=round(time.monotonic()-t,1),log_sha256=sha(e['log']));save('running:'+e['name'])
  if p.returncode not in expected:raise RuntimeError(f"{e['name']}: exit {p.returncode}, expected {expected}")
  return Path(e['log']).read_text()
 run=lambda name,cmd,expected=(0,),timeout=1800:finish(start(name,cmd),expected,timeout)
 cargo=lambda *a:['cargo',*a];rel=['--release','--locked','--offline']
 tests=[x for t in LEGACY for x in('--test',t)]
 try:
  save('waiting_red_runner')
  terminal=lambda:json.loads((red/'status.json').read_text())['state'] in('complete','blocked')
  began=time.monotonic()
  while not terminal():
   try:os.kill(RED_PID,0)
   except ProcessLookupError:
    time.sleep(2);assert terminal(),'red runner died without a final state'
   assert time.monotonic()-began<12*3600,'red runner wait exceeded 12 hours';time.sleep(1)
  s=json.loads((red/'status.json').read_text());r=s['results'][0]
  assert s['state']=='complete' and s['pid']==RED_PID and len(s['results'])==1 and r['exit_code']==101,(s['state'],s.get('error'))
  assert s['head']==HEAD and s['tree_status'].strip()=='?? '+TEST and s['worktree_diff_sha256']==hashlib.sha256(b'').hexdigest()
  assert sha(red/'0.log')==r['log_sha256'];rec['red_results']=check_red((red/'0.log').read_text())
  tree(['?? '+TEST]);assert sha(root/TEST)==pins['red_test'] and sha(root/LOFT)==pins['original_lofting']
  keep=out/'preserved';keep.mkdir();shutil.copy2(red/'0.log',keep/'regression-red.log');shutil.copy2(red/'status.json',keep/'regression-red-status.json');shutil.copy2(root/TEST,keep/'regression-red.rs');shutil.copy2(root/LOFT,keep/'lofting-original.rs')
  for t in LEGACY:shutil.copy2(root/f'crates/model/tests/{t}.rs',keep/(t+'.rs'))
  rec['preserved_sha256']={p.name:sha(p) for p in sorted(keep.iterdir())};save('red_gate_passed_waiting_shared_cargo')
  with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
   fcntl.flock(lock,fcntl.LOCK_EX);assert free()>=16*1024**3,'disk preflight below 16 GiB'
   tree(['?? '+TEST])
   for k,v in dict(red_test=root/TEST,original_lofting=root/LOFT,fixture=root/FIX,candidate_lofting=P+'-lofting.rs',candidate_test=P+'-regression2.rs',legacy_fixture=P+'-legacy-fixture.rs',referee=P+'-referee.py',legacy_audit=P+'-legacy-audit.py').items():assert sha(v)==pins[k],k+' changed'
   # Original production code: legacy suites are green and the exact old fixtures are refused.
   shutil.copyfile(P+'-legacy-fixture.rs',root/LEGFIX);tree(['?? '+TEST,'?? '+LEGFIX])
   names,ok=failing(run('legacy-tests-baseline',cargo('test','-p','openkernel-model',*rel,'--no-fail-fast',*tests)));assert not names and ok;rec['legacy_baseline_passed']=ok
   run('legacy-fixture-build-baseline',cargo('build','-p','openkernel-bench','--example','legacy_unequal_weight_guides',*rel))
   run('legacy-native-baseline',['target/release/examples/legacy_unequal_weight_guides',P+'-legacy-baseline'],timeout=600)
   rows=json.loads(Path(P+'-legacy-baseline/cases.json').read_text());assert len(rows)==7 and all(not x['accepted'] and 'proportional aligned weights' in x['error'] for x in rows)
   # Candidate: exactly one production file and the extended regression.
   shutil.copyfile(P+'-lofting.rs',root/LOFT);shutil.copyfile(P+'-regression2.rs',root/TEST);applied=[' M '+LOFT,'?? '+TEST,'?? '+LEGFIX];tree(applied);rec['candidate_applied']=now()
   (out/'candidate.diff').write_text(git('diff','HEAD'))
   run('fmt',cargo('fmt','--all','--','--check'),timeout=300)
   names,ok=failing(run('new-regression',cargo('test','-p','openkernel-model',*rel,'--no-fail-fast','--test','sheet_varying_rational_sections')));assert not names and ok==6,(names,ok)
   names,ok=failing(run('sheet-unit-tests',cargo('test','-p','openkernel-model',*rel,'--lib','sheet::')));assert not names and ok;rec['sheet_unit_passed']=ok
   text=run('legacy-tests-candidate',cargo('test','-p','openkernel-model',*rel,'--no-fail-fast',*tests),(0,101));assert 'could not compile' not in text
   names,ok=failing(text);rec.update(legacy_candidate_failed=sorted(names),legacy_candidate_passed=ok);assert names<=SUSPECTS and ok+len(names)==rec['legacy_baseline_passed'],names
   run('clippy',cargo('clippy','-p','openkernel-model','-p','openkernel-bench',*rel,'--all-targets','--','-D','warnings'),timeout=3600)
   run('candidate-build',cargo('build','-p','openkernel-bench','--example','varying_rational_section_guides','--example','legacy_unequal_weight_guides',*rel))
   run('candidate-native',['target/release/examples/varying_rational_section_guides',P+'-candidate'],timeout=600)
   run('legacy-native-candidate',['target/release/examples/legacy_unequal_weight_guides',P+'-legacy-candidate'],timeout=600)
  # No cargo below: the shared lock is released.
  tree(applied);assert sha(root/LOFT)==pins['candidate_lofting'] and sha(root/TEST)==pins['candidate_test']
  jobs=[start('candidate-referee',['/usr/bin/python3',P+'-referee.py',P+'-candidate','candidate']),start('legacy-audit-baseline',['/usr/bin/python3',P+'-legacy-audit.py',P+'-legacy-baseline','baseline']),start('legacy-audit-candidate',['/usr/bin/python3',P+'-legacy-audit.py',P+'-legacy-candidate','candidate'])]
  errors=[]
  for j in jobs:
   try:finish(j,(0,),1800)
   except RuntimeError as e:errors.append(str(e))
  assert not errors,errors
  d=json.loads(Path(P+'-candidate/independent-controls.json').read_text());rec['candidate_referee']={k:v for k,v in d.items() if k.startswith('max_') or k=='state'};rec['candidate_records']=len(d['results']);assert len(d['results'])==96
  save('checks_complete_legacy_discrepancies_unresolved' if rec['legacy_candidate_failed'] else 'complete')
 except BaseException as e:
  save('blocked',error=repr(e));traceback.print_exc()
