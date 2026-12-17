from pathlib import Path
from collections import Counter
import json, hashlib
root=Path('/tmp/openkernel-fan-holdout')
out=root/'.referee/randomized-fan-holdout-20261217'
receipt=root/'crates/bench/results/randomized-fan-holdout-20261217'
plan=json.loads((receipt/'plan.json').read_text())
assert hashlib.sha256((receipt/'plan.json').read_bytes()).hexdigest()==(receipt/'plan.sha256').read_text().split()[0]
summary={}
for phase in ['discovery','confirmation']:
 pairs={}
 expected=[r['id'] for r in plan[phase]]
 for key in ['baseline','candidate']:
  report=json.loads((out/(key+'-'+phase+'.json')).read_text())
  rows=report['rows'];by_id={r['id']:r for r in rows}
  assert len(by_id)==len(rows)==len(expected) and set(by_id)==set(expected)
  source_failures=[r['id'] for r in rows if not r['source_valid']]
  for r in rows:
   if r['status']=='pass':
    assert r['occt']['valid'] and r['occt']['solids']==1 and r['occt']['relative_volume_error']<1e-8
  groups={g:dict(passed=sum(r['status']=='pass' for r in rows if r['group']==g),total=sum(r['group']==g for r in rows)) for g in sorted(set(r['group'] for r in rows))}
  summary[key+'_'+phase]=dict(passed=sum(r['status']=='pass' for r in rows),total=len(rows),source_valid=sum(r['source_valid'] for r in rows),source_failures=source_failures,status_counts=dict(Counter(r['status'] for r in rows)),groups=groups)
  pairs[key]=by_id
 assert all(pairs['baseline'][i]['source_valid']==pairs['candidate'][i]['source_valid'] for i in expected),'Source validity changed'
 assert all(pairs['baseline'][i]['status']==pairs['candidate'][i]['status'] for i in expected if not pairs['baseline'][i]['source_valid']),'Source generation failures differ'
 regressions=[i for i in expected if pairs['baseline'][i]['status']=='pass' and pairs['candidate'][i]['status']!='pass']
 improvements=[i for i in expected if pairs['baseline'][i]['status']!='pass' and pairs['candidate'][i]['status']=='pass']
 summary[phase+'_regressions']=regressions;summary[phase+'_improvements']=improvements
 assert not regressions,('Previously passing holdouts regressed',phase,regressions)
assert summary['discovery_improvements'],'No measured discovery win'
controls=root/'.referee/holdout-controls-20261217'
assert len(json.loads((controls/'occt-readback.json').read_text())['rows'])==60
summary['scope']='Frozen randomized discovery plus previously untouched convex-only confirmation; not arbitrary-support coverage or independent reference-fillet equivalence.'
(out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps(summary,indent=2))
