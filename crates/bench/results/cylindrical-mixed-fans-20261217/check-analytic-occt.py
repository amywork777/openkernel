from pathlib import Path
import json,re,hashlib,shutil
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GProp import GProp_GProps
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID
from OCP.BRepGProp import BRepGProp
import sys
r=Path(sys.argv[1]);native=json.loads((r/'wide/results.json').read_text());rows=[]
export=r/'exchange';export.mkdir(exist_ok=True)
for row in native['rows']:
 if row['status']!='pass':continue
 scale=str(row['scale']).removesuffix('.0')
 stem=f"stops-cylinder-{row['n']}-{row['mode']}-{scale}-{row['pose']}-{row['radius']}"
 for ext in ['step','xt']:shutil.copy2(Path('.referee/mixed-carriers/exchange')/f'{stem}.{ext}',export/f'{stem}.{ext}')
 path=export/f'{stem}.step'
 reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M');assert reader.ReadFile(str(path))==IFSelect_RetDone and reader.TransferRoots()>0
 shape=reader.OneShape();it=TopExp_Explorer(shape,TopAbs_SOLID);solids=0
 while it.More():solids+=1;it.Next()
 valid=BRepCheck_Analyzer(shape).IsValid();p=GProp_GProps();BRepGProp.VolumeProperties_s(shape,p,Eps=1e-12)
 expected=float(re.search(r'^V ([^ ]+)',row['stdout'],re.M)[1]);v=p.Mass()
 rows.append(dict(n=row['n'],mode=row['mode'],scale=row['scale'],pose=row['pose'],sha256=hashlib.sha256(path.read_bytes()).hexdigest(),valid=valid,solids=solids,native_volume=expected,occt_readback_volume=v,relative_difference=abs(v-expected)/expected))
 print(rows[-1],flush=True)
(r/'occt-readback.json').write_text(json.dumps({'scope':'Native STEP readback, not independently constructed fillet equivalence','rows':rows},indent=2)+'\n')
assert len(rows)==9 and all(x['valid'] and x['solids']==1 and x['relative_difference']<1e-8 for x in rows)
