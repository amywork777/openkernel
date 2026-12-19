from pathlib import Path
import json,hashlib,collections,subprocess
root=Path('/tmp/openkernel-fillet-section-charts');meta=json.loads((root/'.referee/projection-binaries/binaries.json').read_text())
summary={}
for phase,total in [('previous-post-search-mixed',24),('previous-post-search-convex',12),('previous-search-mixed',24),('previous-search-convex',12),('previous-guide-mixed',24),('previous-guide-convex',12),('previous-too-large-mixed',24),('previous-too-large-convex',12),('previous-timeout-mixed',24),('previous-timeout-convex',12),('previous-projection-mixed',24),('previous-projection-convex',12),('previous-next-mixed',24),('previous-next-convex',12),('previous-seam-mixed',24),('previous-seam-convex',12),('previous-remaining-mixed',24),('previous-remaining-convex',12),('discovery',24),('confirmation',12),('prior-scoped',12),('prior-earlier',12),('round2',24),('previous-mixed',24),('previous-convex',12),('previous-transition-mixed',24),('previous-transition-convex',12),('previous-coupled-mixed',24),('previous-coupled-convex',12),('previous-second-mixed',24),('previous-second-convex',12),('fresh-mixed',24),('fresh-convex',12)]:
 folder=root/'.referee'/('projection-'+phase);rows=[]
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
(root/'.referee/projection-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
assert any(e['gains'] for p,e in summary.items() if p!='metadata' and not p.startswith('fresh-'))
assert summary['fresh-mixed']['candidate']['passed']>summary['fresh-mixed']['baseline']['passed'], 'No independent mixed confirmation gain'
print(json.dumps(summary,indent=2))
