# Diagnostic, not acceptance: does original OCCT read the degree-16 and degree-32 surfaces?
import json,hashlib
from pathlib import Path
from OCP.Geom import Geom_BSplineSurface
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
r=dict(occt_max_degree=Geom_BSplineSurface.MaxDegree_s(),files={})
for p in sorted(Path('/tmp/forge-varying-rational-sections-growth').glob('*.step')):
 q=STEPControl_Reader();e=dict(sha256=hashlib.sha256(p.read_bytes()).hexdigest(),read=q.ReadFile(str(p))==IFSelect_RetDone)
 try:
  q.SetSystemLengthUnit(1000.);e['roots']=q.TransferRoots();s=q.OneShape();e['null']=s.IsNull()
  if not s.IsNull():
   e['faces']=int(TopExp_Explorer(s,TopAbs_FACE).More());e['valid']=BRepCheck_Analyzer(s).IsValid();g=GProp_GProps();BRepGProp.SurfaceProperties_s(s,g,1e-12,False);e['area']=g.Mass()
 except Exception as x:e['error']=repr(x)
 r['files'][p.name]=e
print(json.dumps(r,indent=1))
