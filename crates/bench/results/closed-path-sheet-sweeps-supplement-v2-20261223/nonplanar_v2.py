"""Version 1's non-planar positives and negatives again, with genuine AP214 and AP242. argv: fresh output directory.
Shapes, frozen gate and budgets are unchanged; only the writer is version 2's. The native fields that gate
receives here are synthetic: they exercise its mechanics and are no agreement with the kernel."""
import json,sys
from pathlib import Path
from writer import N,V1,sha,tally,tree
KEYS=('kind','stem','schema')
def main():
 out=Path(sys.argv[1]);code=0
 try:N.main()
 except SystemExit as x:code=int(x.code or 0)
 r=json.loads((out/'nonplanar.json').read_text());old=json.loads((V1/'results/nonplanar.json').read_text());files=tree(out);n=tally(files)
 for part in('positives','negatives'):
  before={tuple(x.get(k) for k in KEYS):x for x in old[part]};assert len(before)==len(r[part])
  for x in r[part]:
   folder=('positive-' if part=='positives' else f"negative-{x['kind']}-")+x['stem'];f=files[f"{folder}/{x['stem']}-{x['schema']}.step"];assert f['schema']==x['schema'];x.update(file_schema=f['schema'],file_sha256=f['sha256'],verdict_in_v1=before[tuple(x.get(k) for k in KEYS)]['accepted'])
 count=lambda part,s,want:[sum(x['accepted']==want for x in r[part] if x['file_schema']==s),sum(x['file_schema']==s for x in r[part])]
 counts={f'{part}, {s}':count(part,s,part=='positives') for part in('positives','negatives') for s in('Ap214','Ap242')}
 ok=code==0 and n==dict(Ap214=36,Ap242=36) and counts=={'positives, Ap214':[8,8],'positives, Ap242':[8,8],'negatives, Ap214':[28,28],'negatives, Ap242':[28,28]}
 changed=sum(x['accepted']!=x['verdict_in_v1'] for p in('positives','negatives') for x in r[p])
 r.update(version=2,state='passed' if ok else 'failed',v1_script_sha256=r.pop('script_sha256'),script_sha256=sha(__file__),writer_sha256=sha(Path(__file__).with_name('writer.py')),headers_sha256=sha(Path(__file__).with_name('headers.py')),file_schemas=n,as_expected=counts,verdicts_changed_from_v1=changed)
 (out/'nonplanar-v2.json').write_text(json.dumps(r,indent=1)+'\n');print('RESULT V2',r['state'],counts,'files by FILE_SCHEMA',n,'verdicts changed from version 1:',changed);sys.exit(not ok)
if __name__=='__main__':main()
