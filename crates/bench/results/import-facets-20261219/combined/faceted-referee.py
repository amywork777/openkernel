import json,sys
from pathlib import Path
sys.path.insert(0,"import-corpus")
from occt_probe import read_shape,measure
p=Path(".referee/takeover/combined/ftc08-work/.referee/takeover/ftc08-faceted.step")
s,_=read_shape(p,{})
r=measure(s)
expected=json.loads(Path(".referee/takeover/tess-audit.json").read_text())
r["volume_relative_error"]=abs(r["volume"]-abs(expected["signed_tetrahedral_sum_m3"]))/abs(expected["signed_tetrahedral_sum_m3"])
r["area_relative_error"]=abs(r["area"]-expected["area_m2"])/expected["area_m2"]
print(json.dumps(r,indent=2))
assert r["valid"] and r["solids"]==1 and r["faces"]==expected["triangle_count"]
assert r["volume_relative_error"]<1e-10 and r["area_relative_error"]<1e-10
