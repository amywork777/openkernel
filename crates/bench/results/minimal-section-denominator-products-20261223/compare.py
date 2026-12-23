"""Which outputs changed? argv: candidate run directory, then its committed `candidate` folder name for the report.
Compares bytes with this folder's frozen baseline and the earlier three-denominator evidence."""
import hashlib,json,sys
from pathlib import Path
here=Path(__file__).parent;run=Path(sys.argv[1]);old=here.parent/'varying-rational-section-guides-20261222'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def same(a,b,pick):
 names=[p.name for p in sorted(a.iterdir()) if p.suffix in('.step','.x_t') and pick(p.name)]
 changed=[n for n in names if sha(a/n)!=sha(b/n)]
 return dict(files=len(names),identical=len(names)-len(changed),changed=changed)
r=dict(
 shared_denominator=same(here/'baseline',run/'out',lambda n:'same-weight' in n),
 one_rail_five_denominators=same(here/'baseline',run/'out',lambda n:'one-guide' in n),
 earlier_shared_denominator=same(old/'candidate',run/'varying',lambda n:'control' in n),
 earlier_three_denominators=same(old/'candidate',run/'varying',lambda n:'control' not in n),
 earlier_unequal_weight_fixtures=same(old/'legacy/candidate',run/'legacy',lambda n:True))
assert not r['shared_denominator']['changed'] and not r['earlier_shared_denominator']['changed'],'a shared-denominator output changed'
print(json.dumps(r,indent=1))
