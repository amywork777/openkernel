"""Independent read-only check of the collected receipt: MODE archive | stage | external."""
import hashlib,json,re,subprocess,sys,tarfile
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');R=root/'crates/bench/results';C=R/'closed-path-sheet-sweeps-corrected-export-20261223/combined-validation';E=Path('/Users/amyzhou/.openkernel-evidence');S=E/'closed-path-bands-final-20261223';N='/tmp/forge-closed-path-bands'
def sha(p):
 h=hashlib.sha256()
 with open(p,'rb') as f:
  for b in iter(lambda:f.read(1<<20),b''):h.update(b)
 return h.hexdigest()
L=lambda p:json.loads(Path(p).read_text());idx=L(C/'evidence-sha256.json');a=L(C/'archive-sha256.json')
if sys.argv[1]=='archive':
 assert sorted(p.name for p in C.glob('evidence.tar.gz.part*'))==[p['file'] for p in a['parts']];h=hashlib.sha256()
 for p in a['parts']:
  d=(C/p['file']).read_bytes();assert len(d)==p['bytes'] and hashlib.sha256(d).hexdigest()==p['sha256'];h.update(d)
 assert h.hexdigest()==a['sha256'] and sum(p['bytes'] for p in a['parts'])==a['bytes']
 cat=subprocess.Popen(['/bin/cat',*[str(C/p['file']) for p in a['parts']]],stdout=subprocess.PIPE);got={}
 with tarfile.open(fileobj=cat.stdout,mode='r|gz') as t:
  for m in t:assert m.isfile() and m.name not in got and not m.name.startswith('/') and '..' not in m.name.split('/');got[m.name]=hashlib.sha256(t.extractfile(m).read()).hexdigest()
 cat.stdout.read();assert cat.wait()==0 and got.pop('evidence-sha256.json')==sha(C/'evidence-sha256.json') and got==idx and len(got)==a['verified_members']
 print('ARCHIVE_OK members',len(got),'plus index;',json.dumps(a,indent=1))
elif sys.argv[1]=='stage':
 live={str(p.relative_to(S)):sha(p) for p in S.rglob('*') if p.is_file()};assert live.pop('evidence-sha256.json')==sha(C/'evidence-sha256.json') and live==idx
 assert sha(E/(S.name+'-evidence.tar.gz'))==a['sha256'];v=L(C/'validation.json')
 for n in ('validation.json','report-index.json'):assert sha(C/n)==idx[n]
 print('STAGE_OK',len(live),{k:v[k] for k in ('state','validated_source','validated_base','source_batches','import_post_checks','executed_rust_tests','rust_failed','rust_ignored','python_passed','python_optional_skips','model_integration_binaries','domain_checks','evidence_history','publication_authorized','published_at_receipt')})
 for p in sorted(C.iterdir()):
  if p.is_file():print(sha(p),p.stat().st_size,p.name)
else:
 m=L(N+'-manifest.json');o='orchestration/forge-closed-path-bands-'
 for x in ('manifest.json','launch-receipt.json','launch.log','manual-reviews.json','manual-paired-audit.json','combined-status.json','combined.log','import-post-status.json','collect.py'):assert idx[o+x]==sha(N+'-'+x),x
 assert idx[o+'launch.log']==idx[o+'launch-receipt.json'] and idx[o+'collect.py']==m['postrun_sha256']['-collect.py']
 P={b['batch']:b['sha256'] for b in L(N+'-parent-verification.json')['batches']};mine={b['batch']:b['sha256'] for b in L('/tmp/forge-closed-path-prod/batches.json')}
 logs={k[5:-4]:h for k,h in idx.items() if k.startswith('logs/')};assert logs==P==mine and len(logs)==40
 raw='raw/.referee/closed-path-bands-combined/';z=L(S/(raw+'new-closed-path-sweeps/original-fixture-miss.json'));assert z['exit_code']==1 and z['targets']==[72,88]
 v=R/'closed-path-sheet-sweeps-20261223/referee.py';g=(S/'logs/exchange_closed_path_sweeps.log').read_text();w=re.findall(r'referee\.py:(\d+): RuntimeWarning: (.*)',g)
 same=[];stamp=[];n=0;old=root/'.referee/minimal-section-products-combined';skip='import-post/'
 for p in sorted(old.rglob('*.step')):
  r=str(p.relative_to(old));q=S/(raw+r)
  if r.startswith(skip) or not q.is_file():continue
  n+=1
  if sha(p)==sha(q):same.append(r);continue
  x,y=p.read_text().splitlines(),q.read_text().splitlines();d=[(i,j) for i,j in zip(x,y) if i!=j];assert len(x)==len(y) and len(d)==1 and all(k.startswith("FILE_NAME('Open CASCADE Shape Model','2026-12-23T") for k in d[0]) and re.sub(r"'2026-12-23T[\d:]+'",'T',d[0][0])==re.sub(r"'2026-12-23T[\d:]+'",'T',d[0][1]),r;stamp.append(r)
 print('EXTERNAL_OK launch log is a copy of the receipt; 40 logs match both reviews; original fixture',z['targets'],'exit',z['exit_code'],'warnings',{k:w.count(k) for k in sorted(set(w))},'published STEP files compared',n,'identical',len(same),'timestamp only',stamp)
