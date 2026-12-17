"""Retain OCCT's standard area estimates across requested tolerances."""
from pathlib import Path
import json
from OCP.STEPControl import STEPControl_Reader
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
rows=[]
for path in sorted(Path('.referee/chart-crossings').glob('*.step')):
 reader=STEPControl_Reader();reader.ReadFile(str(path));reader.TransferRoots();shape=reader.OneShape();values=[]
 for eps in [1e-7,1e-9,1e-11,1e-13,1e-14]:
  props=GProp_GProps();estimated=BRepGProp.SurfaceProperties_s(shape,props,eps,False)
  values.append({'requested_relative_tolerance':eps,'area_mm2':props.Mass(),'reported_relative_error':estimated})
 rows.append({'file':path.name,'estimates':values})
Path('.referee/chart-crossings/quadrature.json').write_text(json.dumps(rows,indent=2)+'\n')
