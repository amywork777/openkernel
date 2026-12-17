"""Independent OCCT readback, orientation, displacement and solid-mass checks."""
import json, math
from pathlib import Path
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID,TopAbs_REVERSED
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.gp import gp_Pnt,gp_Vec
out=Path('.referee/conical-layers')
def read(name):
    reader=STEPControl_Reader();assert reader.ReadFile(str(out/name))==IFSelect_RetDone
    reader.TransferRoots();shape=reader.OneShape();assert BRepCheck_Analyzer(shape).IsValid()
    return shape
def count(shape,kind):
    e=TopExp_Explorer(shape,kind);n=0
    while e.More():n+=1;e.Next()
    return n
def face(shape):
    assert count(shape,TopAbs_FACE)==1 and count(shape,TopAbs_SOLID)==0
    return TopoDS.Face_s(TopExp_Explorer(shape,TopAbs_FACE).Current())
report=[]
for row in json.loads((out/'cases.json').read_text()):
    source=face(read(row['source']));offset=face(read(row['offset']));layer=read(row['layer'])
    assert source.Orientation()==offset.Orientation()
    a,b=BRep_Tool.Surface_s(source),BRep_Tool.Surface_s(offset)
    sign=-1 if source.Orientation()==TopAbs_REVERSED else 1
    errors=[]
    for i in range(13):
        for j in range(13):
            u=row['u'][0]+(row['u'][1]-row['u'][0])*(.05+.9*i/12)
            v=row['v'][0]+(row['v'][1]-row['v'][0])*(.05+.9*j/12)
            p=gp_Pnt();du=gp_Vec();dv=gp_Vec();a.D1(u,v,p,du,dv)
            normal=du.Crossed(dv);normal.Normalize();normal.Multiply(sign*row['distance'])
            target=p.Translated(normal);projection=GeomAPI_ProjectPointOnSurf(target,b)
            assert projection.NbPoints()>0;errors.append(projection.LowerDistance())
    assert max(errors)<1e-6
    assert count(layer,TopAbs_SOLID)==1
    props=GProp_GProps();BRepGProp.VolumeProperties_s(layer,props,1e-10,False,False)
    volume=props.Mass();relative=abs(volume-row['native_volume'])/row['native_volume']
    assert volume>0 and relative<1e-7,(row['key'],volume,row['native_volume'],relative)
    report.append(dict(key=row['key'],valid=True,solid_count=1,samples=len(errors),max_offset_error=max(errors),relative_volume_error=relative))
(out/'referee.json').write_text(json.dumps(report,indent=2)+'\n')
print('OCCT passed',len(report),'conical offsets and single-solid layers')
