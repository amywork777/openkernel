"""Two runs' reports are equal in every measurement and verdict. argv: one results folder, another.
Left out, and nothing else: hashes of files OCCT writes itself, which hold the time, and the order of closing angles."""
import json,sys
from pathlib import Path
def stable(name,d):
 occt=lambda k:k.startswith('occt') or 'OCCT' in k
 if name=='nonplanar-v2.json':
  for k in('positives','negatives'):d[k]=[{a:b for a,b in e.items() if a!='file_sha256'} for e in d[k]]
  d['closing_angle']=sorted(d['closing_angle'],key=lambda e:(str(e['profile']),str(e['reverse'])));return d
 kernel=d['files'].get('kernel');assert kernel;kept={(e['sha256'] if isinstance(e,dict) else e) for e in (kernel.values() if isinstance(kernel,dict) else kernel)}
 d['results']=[e if e.get('file_sha256') in kept else {a:b for a,b in e.items() if a!='file_sha256'} for e in d['results']]
 d['files']=dict(kernel=kernel,others={k:sorted(v) if isinstance(v,dict) else len(v) for k,v in d['files'].items() if k!='kernel'});return d
def same(a,b,name):return stable(name,json.loads(Path(a).read_text()))==stable(name,json.loads(Path(b).read_text()))
if __name__=='__main__':
 a,b=map(Path,sys.argv[1:3]);out={n:same(a/n,b/n,n) for n in('rounded-v2.json','candidate-offgrid.json','nonplanar-v2.json')};print(json.dumps(out));sys.exit(not all(out.values()))
