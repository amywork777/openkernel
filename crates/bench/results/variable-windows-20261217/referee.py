"""Independent OCCT STEP validity and sampled normal displacement."""
import json, math
from pathlib import Path
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE,TopAbs_REVERSED
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.gp import gp_Pnt,gp_Vec
from OCP.Geom import Geom_ConicalSurface,Geom_RectangularTrimmedSurface
out=Path('.referee/variable-windows')
def read(name):
    reader=STEPControl_Reader()
    assert reader.ReadFile(str(out/name))==IFSelect_RetDone
    reader.TransferRoots();shape=reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(),name
    exp=TopExp_Explorer(shape,TopAbs_FACE)
    assert exp.More()
    face=TopoDS.Face_s(exp.Current());exp.Next();assert not exp.More()
    return face
reports=[]
for row in json.loads((out/'cases.json').read_text()):
    source,offset=read(row['source']),read(row['offset'])
    assert source.Orientation()==offset.Orientation()
    a,b=BRep_Tool.Surface_s(source),BRep_Tool.Surface_s(offset)
    basis=a
    while isinstance(basis,Geom_RectangularTrimmedSurface):
        basis=basis.BasisSurface()
    sign=-1 if source.Orientation()==TopAbs_REVERSED else 1
    errors=[]
    for i in range(17):
        for j in range(19):
            x,y=i/16,j/18
            u=row['u'][0]+(row['u'][1]-row['u'][0])*x
            v=row['v'][0]+(row['v'][1]-row['v'][0])*y
            values=row['values']
            distance=(1-x)*((1-y)*values[0][0]+y*values[0][1])+x*((1-y)*values[1][0]+y*values[1][1])
            # Kernel cone V is axial distance. STEP/OCCT cone V is slant
            # distance, so compare the same physical source point.
            source_v=v/math.cos(basis.SemiAngle()) if isinstance(basis,Geom_ConicalSurface) else v
            p=gp_Pnt();du=gp_Vec();dv=gp_Vec();a.D1(u,source_v,p,du,dv)
            normal=du.Crossed(dv);normal.Normalize();normal.Multiply(sign*distance)
            projection=GeomAPI_ProjectPointOnSurf(p.Translated(normal),b)
            assert projection.NbPoints()>0
            errors.append(projection.LowerDistance())
    assert max(errors)<1e-6,(row['key'],max(errors))
    reports.append(dict(key=row['key'],valid=True,samples=len(errors),max_offset_error=max(errors)))
(out/'referee.json').write_text(json.dumps(reports,indent=2)+'\n')
print('OCCT passed',len(reports),'variable-window offsets')
