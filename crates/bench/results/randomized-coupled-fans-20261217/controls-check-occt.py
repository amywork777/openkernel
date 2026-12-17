from pathlib import Path
import json,re,hashlib,sys
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GProp import GProp_GProps
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID
from OCP.BRepGProp import BRepGProp
root=Path(sys.argv[1]);report=root/'occt-readback.json';rows=json.loads(report.read_text())['rows'] if report.exists() else []
for c in json.loads((root/'accepted-exchange.json').read_text())['rows']:
 p=Path(c['step']);prior=[r for r in rows if r['file']==p.name]
 if prior:
  assert len(prior)==1
  r=prior[0];assert r['sha256']==hashlib.sha256(p.read_bytes()).hexdigest() and r['xt_sha256']==hashlib.sha256(Path(c['xt']).read_bytes()).hexdigest()
  assert r['valid'] and r['solids']==1 and r['relative_difference']<1e-8
  continue
 reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M')
 assert reader.ReadFile(str(p))==IFSelect_RetDone and reader.TransferRoots()>0
 s=reader.OneShape();it=TopExp_Explorer(s,TopAbs_SOLID);count=0
 while it.More():count+=1;it.Next()
 props=GProp_GProps();BRepGProp.VolumeProperties_s(s,props,Eps=1e-12)
 expected=float(re.search(r'^V ([^ ]+)',c['stdout'],re.M)[1]);v=props.Mass()
 row={k:c[k] for k in ['kind','n','mode','scale','pose','radius']}
 row.update(file=p.name,sha256=hashlib.sha256(p.read_bytes()).hexdigest(),xt_sha256=hashlib.sha256(Path(c['xt']).read_bytes()).hexdigest(),valid=BRepCheck_Analyzer(s).IsValid(),solids=count,native_volume=expected,occt_volume=v,relative_difference=abs(v-expected)/expected)
 rows.append(row);(root/'occt-readback.json').write_text(json.dumps({'scope':'STEP readback, not reference-fillet parity','rows':rows},indent=2)+'\n')
 print(row,flush=True)
 assert row['valid'] and count==1 and row['relative_difference']<1e-8,row
assert len(rows)==60
