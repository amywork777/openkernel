from pathlib import Path
import json,hashlib,collections,subprocess
root=Path('/tmp/openkernel-fan-seam-final');meta=json.loads((root/'.referee/seam-regression-binaries/binaries.json').read_text())
summary={}
for phase,total in [('previous-remaining-mixed',24),('previous-remaining-convex',12),('discovery',24),('confirmation',12),('prior-scoped',12),('prior-earlier',12),('round2',24),('previous-mixed',24),('previous-convex',12),('previous-transition-mixed',24),('previous-transition-convex',12),('previous-coupled-mixed',24),('previous-coupled-convex',12),('previous-second-mixed',24),('previous-second-convex',12),('fresh-mixed',24),('fresh-convex',12)]:
 folder=root/'.referee'/('seam-regression-'+phase);rows=[]
 for p in sorted(folder.glob('results-*.json')):
  data=json.loads(p.read_text());assert data['binaries']==meta;rows+=data['rows']
 assert len(rows)==2*total,(phase,len(rows))
 assert len({(r['binary'],r['id']) for r in rows})==len(rows)
 b={r['id']:r for r in rows if r['binary']=='baseline'};a={r['id']:r for r in rows if r['binary']=='candidate'};assert a.keys()==b.keys()
 regressions=[i for i in a if b[i]['status']=='pass' and a[i]['status']!='pass']
 gains=[i for i in a if b[i]['status']!='pass' and a[i]['status']=='pass']
 assert not regressions,(phase,regressions)
 assert all(a[i]['source_valid']==b[i]['source_valid'] for i in a),(phase,'source validity changed')
 for r in rows:
  if r['status']=='pass':
   assert r['returncode']==0 and r['source_valid']
   occt=r['occt'];assert occt['valid'] and occt['solids']==1 and occt['relative_volume_error']<1e-8
   for ext in ['step','xt']:
    artifact=folder/(r['binary']+'-'+r['id']+'.'+ext)
    assert hashlib.sha256(artifact.read_bytes()).hexdigest()==occt[ext+'_sha256']
 def stats(rr):return dict(passed=sum(r['status']=='pass' for r in rr),total=len(rr),source_valid=sum(r['source_valid'] for r in rr),statuses=dict(collections.Counter(r['status'] for r in rr)))
 entry=dict(baseline=stats(list(b.values())),candidate=stats(list(a.values())),gains=gains,regressions=regressions)
 if phase.startswith('fresh-'):
  entry['populations']={str(mode):{key:stats([r for r in rr.values() if r['mode']==mode]) for key,rr in [('baseline',b),('candidate',a)]} for mode in [0,1]}
 summary[phase]=entry
summary['metadata']=meta
(root/'.referee/seam-regression-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
assert summary['discovery']['candidate']['passed']>summary['discovery']['baseline']['passed']
assert summary['fresh-mixed']['candidate']['passed']>summary['fresh-mixed']['baseline']['passed'], 'No independent mixed confirmation gain'
print(json.dumps(summary,indent=2))
