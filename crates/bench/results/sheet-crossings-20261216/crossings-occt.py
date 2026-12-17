from pathlib import Path
import json,hashlib,importlib.metadata
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID,TopAbs_FACE
from OCP.TopoDS import TopoDS
import importlib.util
spec=importlib.util.spec_from_file_location("surface_integral",Path(__file__).with_name("crossings-surface-integral.py"));surface_integral=importlib.util.module_from_spec(spec);spec.loader.exec_module(surface_integral)
out=Path('.referee/chart-crossings');report={'occt_version':importlib.metadata.version('cadquery-ocp'),'shapes':[]}
for path in sorted(out.rglob('*.step')):
 reader=STEPControl_Reader();assert reader.ReadFile(str(path))==IFSelect_RetDone
 assert reader.TransferRoots()>0
 shape=reader.OneShape();valid=BRepCheck_Analyzer(shape).IsValid()
 props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False);raw_area=props.Mass();area=0.;surface_faces=[]
 faces=TopExp_Explorer(shape,TopAbs_FACE)
 while faces.More():
  face=TopoDS.Face_s(faces.Current())
  measure=surface_integral.area(face)
  assert abs(measure['u_primitive_area_mm2']-measure['v_primitive_area_mm2'])<1e-9*max(1,measure['u_primitive_area_mm2'])
  surface_faces.append(measure);area+=measure['u_primitive_area_mm2']
  faces.Next()
 props=GProp_GProps();BRepGProp.VolumeProperties_s(shape,props,1e-10,True,False);volume=props.Mass()
 solids=0;ex=TopExp_Explorer(shape,TopAbs_SOLID)
 while ex.More():solids+=1;ex.Next()
 assert solids==(0),(path,solids)
 row={'file':path.name,'sha256':hashlib.sha256(path.read_bytes()).hexdigest(),'valid':valid,'area_mm2':area,'raw_occt_area_mm2':raw_area,'surface_knot_span_integrals':surface_faces,'volume_mm3':volume if solids else 0.,'signed_shell_integral_mm3':volume,'solids':solids}
 report['shapes'].append(row);print(json.dumps(row),flush=True)
(out/'occt-validation.json').write_text(json.dumps(report,indent=2)+'\n')
assert all(r['valid'] for r in report['shapes'])
