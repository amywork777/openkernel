"""The corrected-export fixture against the frozen one, both run by one build. argv: frozen output, corrected output.
Nothing here judges geometry: that is the unchanged referee's work. This shows that the copy changes exports only.
Refuses links, so no file can stand in for one the fixture did not write."""
import difflib,hashlib,json,sys
from pathlib import Path
R=Path(__file__).resolve().parents[4];X=R/'crates/bench/examples';B=R/'crates/bench/results'
sys.path.insert(0,str(B/'closed-path-sheet-sweeps-supplement-v2-20261223'));sys.dont_write_bytecode=True
from headers import check
old,new=Path(sys.argv[1]),Path(sys.argv[2]);sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
freeze=json.loads((B/'closed-path-sheet-sweeps-20261223/freeze.json').read_text());pins=freeze['files']
a,b=X/'closed_path_sheet_sweeps.rs',X/'closed_path_sheet_sweeps_v2.rs';referee=B/'closed-path-sheet-sweeps-20261223/referee.py'
assert sha(a)==pins[str(a.relative_to(R))] and sha(referee)==pins[str(referee.relative_to(R))],'a frozen file changed'
diff=[x for x in difflib.unified_diff(a.read_text().splitlines(),b.read_text().splitlines(),lineterm='',n=0)][2:]
WANT=['-            // Two-face workarounds are described by their counts and area only.','-            let exchange = (counts(body)[0] == 1)','-                .then(|| exchange(body, out, stem).err())','-                .flatten()','-                .map(|e| e.to_string());',
 '+            // Every accepted body is exported; one-face bodies are also sampled.','+            let exchange = exchange(body, out, stem).err().map(|e| e.to_string());']
assert len([x for x in diff if x.startswith('@@')])==1 and [x for x in diff if not x.startswith('@@')]==WANT,'the copy differs elsewhere'
names=lambda d:{p.name for p in d.iterdir()}-{'referee.json'};A,N=names(old),names(new)
for d in(old,new):assert not d.is_symlink() and all(p.is_file() and not p.is_symlink() and p.stat().st_nlink==1 for p in d.iterdir()),'a link or folder'
assert A<=N;changed=[p for p in sorted(A) if sha(old/p)!=sha(new/p)];assert not changed,changed
rows=json.loads((new/'cases.json').read_text());many=[r for r in rows if r['accepted'] and r['counts'][0]>1];files=lambda s:[s+'-Ap214.step',s+'-Ap242.step',s+'.x_t']
rings=[r for r in many if r['kind']=='target'];sewn=[r for r in many if r['kind']=='sewn'];assert len(rings)+len(sewn)==len(many) and len(rings)==8 and all(r['path']=='rounded' for r in rings)
assert N-A=={f for r in many for f in files(r['stem'])},'unexpected new files'
# exchange() writes a file, reads it back natively, and compares body count, topology, counts and area within 1e-7.
assert all(r['exchange_error'] is None and r['problems']==0 for r in many),'native readback of a new export'
schemas={}
for r in many:
 for x in('Ap214','Ap242'):
  got=check(new/f"{r['stem']}-{x}.step");schemas.setdefault(x,set()).add(got);assert sha(new/f"{r['stem']}-Ap214.step")!=sha(new/f"{r['stem']}-Ap242.step")
report=dict(method='two fixtures, one build, fresh outputs, no links',source_sha256=dict(frozen_fixture=sha(a),corrected_fixture=sha(b),referee=sha(referee)),mechanical_diff=diff,files=dict(frozen=len(A),corrected=len(N),shared_and_identical=len(A)),
 shared_by_kind={k:sum(p.endswith(k) for p in A) for k in('.step','.x_t','.samples.json','cases.json')},cases_json_identical=True,cases=len(rows),new_exports=dict(rounded_rings=len(rings),sewn_controls=len(sewn),files=len(N-A)),native_readbacks_passed=3*len(many),schemas={k:sorted(v) for k,v in schemas.items()},
 rings=[dict(stem=r['stem'],counts=r['counts'],native_area=r['native_area'],sha256={f:sha(new/f) for f in files(r['stem'])}) for r in rings],sewn=[dict(stem=r['stem'],counts=r['counts'],sha256={f:sha(new/f) for f in files(r['stem'])}) for r in sewn])
print(json.dumps(report,indent=1))
