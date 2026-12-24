"""Independent read-only check of the collected receipt: MODE archive | stage | external."""
import hashlib,json,os,subprocess,sys,tarfile
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');C=root/'crates/bench/results/minimal-section-denominator-products-20261223/combined-validation';E=Path('/Users/amyzhou/.openkernel-evidence');S=E/'minimal-section-products-final-20261223'
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest();L=lambda p:json.loads(Path(p).read_text());idx=L(C/'evidence-sha256.json')
if sys.argv[1]=='archive':
 a=L(C/'archive-sha256.json');assert sorted(p.name for p in C.glob('evidence.tar.gz.part*'))==[p['file'] for p in a['parts']]
 for p in a['parts']:assert sha(C/p['file'])==p['sha256'] and (C/p['file']).stat().st_size==p['bytes']
 cat=subprocess.Popen(['/bin/cat',*[str(C/p['file']) for p in a['parts']]],stdout=subprocess.PIPE);got={}
 with tarfile.open(fileobj=cat.stdout,mode='r|gz') as t:
  for m in t:assert m.isfile() and m.name not in got;got[m.name]=hashlib.sha256(t.extractfile(m).read()).hexdigest()
 cat.stdout.read();cat.wait();assert got.pop('evidence-sha256.json')==sha(C/'evidence-sha256.json') and got==idx
 assert not [k for k in idx if 'process-inspection' in k or 'attempt1' in k and 'minimal-section-products' in k.split('/')[-1]];print('older milestone names containing attempt1:',[k for k in idx if 'attempt1' in k]);print('ARCHIVE_OK members',len(got),'plus index;',json.dumps(a,indent=1))
elif sys.argv[1]=='stage':
 live={str(p.relative_to(S)):sha(p) for p in S.rglob('*') if p.is_file()};assert live.pop('evidence-sha256.json')==sha(C/'evidence-sha256.json') and live==idx
 t=E/'minimal-section-products-final-20261223-evidence.tar.gz';assert sha(t)==L(C/'archive-sha256.json')['sha256'];v=L(C/'validation.json')
 for n in ('validation.json','report-index.json'):assert sha(C/n)==idx[n]
 print('STAGE_OK',len(live),{k:v[k] for k in ('state','validated_source','source_batches','import_post_checks','executed_rust_tests','rust_failed','rust_ignored','python_passed','python_optional_skips','model_integration_binaries','publication_authorized','published_at_receipt','evidence_history')})
 for p in sorted(C.iterdir()):print(sha(p),p.stat().st_size,p.name)
else:
 A=E/'minimal-section-products-attempt1-failed-20261223';n=0
 for l in (A/'sha256.txt').read_text().splitlines():h,p=l.split('  ',1);assert sha(A/p)==h,p;n+=1
 B=E/'minimal-section-products-attempt1-venv-rollback-20261223';r=L(B/'receipt.json');k='lib/python3.12/site-packages/'
 for p,h in {**r['installed_files'],**r['bytecode_cache_files_moved_with_them']}.items():assert sha(B/p[len(k):])==h,p
 assert sha(B/'before.json')==r['before_sha256'] and sha(B/'after.json')==r['after_sha256']
 print('EXTERNAL_OK attempt1 indexed',n,'raw',len(L(A/'index.json')),{x:sha(A/x) for x in ('sha256.txt','index.json','provenance.json','reset.json')},'rollback',{x:sha(B/x) for x in ('receipt.json','before.json','after.json')})
 D=E/'minimal-section-products-cleanup-20261223';print('cleanup',{p.name:sha(p) for p in D.iterdir()})
