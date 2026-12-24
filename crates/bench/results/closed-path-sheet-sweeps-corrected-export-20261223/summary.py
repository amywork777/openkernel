"""Counts and largest target errors, recomputed from the records of one run. argv: run folder."""
import hashlib,json,sys
from pathlib import Path
W=Path(sys.argv[1]);J=lambda p:json.loads((W/p).read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
KEYS=('native_relative_area_error','occt_relative_area_error','native_position_error','position_error','normal_error')
out={}
for name in('frozen','corrected'):
 d=J(name+'/referee.json');t=[e for e in d['results'] if e['kind']=='target'];ok=[e for e in t if e['accepted']]
 assert d['script_sha256']=='ba6be7e5db25e255d7d70864b24bc02933bbf1420d30d13e49ebb6e840c167e5' and all(sha(W/name/p)==h for p,h in d['artifact_sha256'].items())
 out[name]=dict(state=d['state'],targets=[len(ok),len(t)],by_path=d['passed_targets_by_path'],passed=d['passed'],failures=sorted({e['failure'] for e in t if not e['accepted']}),target_maxima={k:max((e[k] for e in ok if k in e),default=None) for k in KEYS},rounded_maxima={k:max((e[k] for e in ok if k in e and e['path']=='rounded'),default=None) for k in KEYS},faces=sorted({e['faces'] for e in ok if 'faces' in e}),refused=[r['stem'] for r in d['refusals'] if not r['accepted']],accepted_refusals=[r['stem'] for r in d['refusals'] if r['accepted']])
a,b=(J(n+'/referee.json')['results'] for n in('frozen','corrected'));key=lambda e:(e['stem'],e['schema']);b={key(e):e for e in b}
split=[e for e in a if e['kind']=='target' and e['path']=='rounded'];rest=[e for e in a if e not in split];assert len(split)==16 and all(b[key(e)]==e for e in rest);out['records_unchanged_between_fixtures']=len(rest)
for n in('rounded/rounded-v2.json','smooth/candidate-offgrid.json'):
 d=J(n);out[n]={k:v for k,v in d.items() if not isinstance(v,(list,dict)) or (isinstance(v,dict) and len(json.dumps(v))<3000)}
s=J('status.json');out['run']=dict(head=s['head'],tree_status=s['tree_status'],minimum_free_bytes=s['minimum_free_bytes'],exits=[[' '.join(r['command'])[-90:],r['exit_code'],r['seconds']] for r in s['results']])
print(json.dumps(out,indent=1))
