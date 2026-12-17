"""Validate synthetic rounded exports with the local independent OCCT referee."""
import hashlib,json,re,sys
from pathlib import Path
import OCP
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
root=Path(__file__).resolve().parent
native=json.loads((root/'results.json').read_text())
rows=[]
for row in native['rows']:
 path=Path('.referee/general-corners/exchange')/f"{row['kind']}-{row['valence']}-3.step"
 reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M')
 assert reader.ReadFile(str(path))==IFSelect_RetDone
 assert reader.TransferRoots()>0
 shape=reader.OneShape();valid=BRepCheck_Analyzer(shape).IsValid()
 props=GProp_GProps();BRepGProp.VolumeProperties_s(shape,props,Eps=1e-12)
 volume=props.Mass();expected=float(re.search(r'^V (\S+)',row['stdout'],re.M)[1])
 rows.append({'file':path.name,'sha256':hashlib.sha256(path.read_bytes()).hexdigest(),'valid':valid,'occt_volume':volume,'native_volume':expected,'relative_volume_difference':abs(volume-expected)/abs(volume)})
 print(path.name,valid,rows[-1]['relative_volume_difference'],flush=True)
(root/'occt.json').write_text(json.dumps({'ocp_version':getattr(OCP,'__version__','unknown'),'rows':rows},indent=2)+'\n')
assert all(r['valid'] for r in rows)
