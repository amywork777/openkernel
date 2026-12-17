from pathlib import Path
import sys,json,re,shutil,hashlib
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GProp import GProp_GProps
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID
from OCP.BRepGProp import BRepGProp
root=Path(sys.argv[1]);src=Path('.referee/mixed-fan-primary/exchange');export=root/'exchange';export.mkdir(exist_ok=True)
out=[]
for r in json.loads((root/'results.json').read_text())['rows']:
 stem=f"sphere-{r['n']}-{r['mode']}-{str(r['scale']).removesuffix('.0')}-{r['pose']}-{r['radius']}"
 for ext in ['step','xt']:shutil.copy2(src/f'{stem}.{ext}',export/f'{stem}.{ext}')
 path=export/f'{stem}.step';reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M')
 assert reader.ReadFile(str(path))==IFSelect_RetDone and reader.TransferRoots()>0
 s=reader.OneShape();it=TopExp_Explorer(s,TopAbs_SOLID);n=0
 while it.More():n+=1;it.Next()
 p=GProp_GProps();BRepGProp.VolumeProperties_s(s,p,Eps=1e-12)
 expected=float(re.search(r'^V ([^ ]+)',r['stdout'],re.M)[1]);v=p.Mass()
 row=dict(n=r['n'],scale=r['scale'],pose=r['pose'],sha256=hashlib.sha256(path.read_bytes()).hexdigest(),valid=BRepCheck_Analyzer(s).IsValid(),solids=n,native_volume=expected,occt_readback_volume=v,relative_difference=abs(v-expected)/expected)
 out.append(row)
 print(row,flush=True)
(root/'occt-readback.json').write_text(json.dumps({'scope':'Readback only, not an independently constructed reference fillet','rows':out},indent=2)+'\n')

assert all(r['valid'] and r['solids']==1 and r['relative_difference']<1e-8 for r in out), 'Primary mass gate failed'

print('PRIMARY OCCT6/6 AND MASS GATE PASSED',flush=True)
