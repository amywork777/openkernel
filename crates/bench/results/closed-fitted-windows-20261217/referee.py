"""Independent OCP normal displacement and parallel-surface integrals."""
import argparse,json,math
from pathlib import Path
import numpy as np
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID,TopAbs_REVERSED
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.gp import gp_Pnt,gp_Vec
p=argparse.ArgumentParser();p.add_argument("--output",default=".referee/closed-fitted-windows")
args=p.parse_args();out=Path(args.output)
def count(shape,kind):
    e=TopExp_Explorer(shape,kind);n=0
    while e.More():n+=1;e.Next()
    return n
def read(name,solid=False):
    r=STEPControl_Reader()
    assert r.ReadFile(str(out/name))==IFSelect_RetDone
    assert r.TransferRoots()>0
    shape=r.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(),name
    assert count(shape,TopAbs_FACE)==(2 if solid else 1),name
    assert count(shape,TopAbs_SOLID)==int(solid),name
    return shape,TopoDS.Face_s(TopExp_Explorer(shape,TopAbs_FACE).Current())
def integrate(surface,order):
    # Integrate each actual spline span, not a mesh or a global grid.
    x,w=np.polynomial.legendre.leggauss(order)
    def nodes(knots):
        return [(float((a+b)/2+(b-a)*t/2),float(weight*(b-a)/2))
                for a,b in zip(knots,knots[1:]) for t,weight in zip(x,w)]
    un=nodes([surface.UKnot(i) for i in range(1,surface.NbUKnots()+1)])
    vn=nodes([surface.VKnot(i) for i in range(1,surface.NbVKnots()+1)])
    point=gp_Pnt()
    du,dv,duu,dvv,duv=[gp_Vec() for _ in range(5)]
    area=mean=gauss=0.
    for u,wu in un:
        for v,wv in vn:
            surface.D2(u,v,point,du,dv,duu,dvv,duv)
            cross=du.Crossed(dv);jac=cross.Magnitude()
            assert jac>0
            normal=cross.Multiplied(1/jac)
            nu=duu.Crossed(dv).Added(du.Crossed(duv))
            nv=duv.Crossed(dv).Added(du.Crossed(dvv))
            nu.Subtract(normal.Multiplied(nu.Dot(normal)));nu.Multiply(1/jac)
            nv.Subtract(normal.Multiplied(nv.Dot(normal)));nv.Multiply(1/jac)
            weight=wu*wv
            area+=weight*jac
            mean+=weight*nu.Crossed(dv).Added(du.Crossed(nv)).Dot(normal)
            gauss+=weight*nu.Crossed(nv).Dot(normal)
    return np.array([area,mean,gauss])
rows=json.loads((out/"cases.json").read_text());assert len(rows)==24
report=[];cache={}
for row in rows:
    assert row["accepted"]
    _,source=read(row["source"])
    restored_shape,restored=read(row["restored"])
    assert source.Orientation()==restored.Orientation(),row["key"]
    shape,offset=read(row["offset"])
    layer,_=read(row["layer"],True)
    assert source.Orientation()==offset.Orientation(),row["key"]
    a,b=BRep_Tool.Surface_s(source),BRep_Tool.Surface_s(offset)
    recovered=BRep_Tool.Surface_s(restored)
    restoration_errors=[]
    sign=-1 if source.Orientation()==TopAbs_REVERSED else 1
    distance=row["distance"]*sign
    errors=[]
    for i in range(19):
        for j in range(17):
            u=row["u"][0]+math.tau*(i+.31)/19
            v=row["v"][0]+math.tau*(j+.27)/17
            point,du,dv=gp_Pnt(),gp_Vec(),gp_Vec()
            a.D1(u,v,point,du,dv)
            restoration=GeomAPI_ProjectPointOnSurf(point,recovered)
            assert restoration.NbPoints()>0
            restoration_errors.append(restoration.LowerDistance())
            normal=du.Crossed(dv);normal.Normalize();normal.Multiply(distance)
            projection=GeomAPI_ProjectPointOnSurf(point.Translated(normal),b)
            assert projection.NbPoints()>0,row["key"]
            errors.append(projection.LowerDistance())
    assert max(restoration_errors)<1e-6,(row["key"],max(restoration_errors))
    assert max(errors)<1e-6,(row["key"],max(errors))
    key=(row["scale"],row["reverse"],row["key"].split("-")[-1])
    if key not in cache:
        integral=integrate(a,6);confirm=integrate(a,8)
        # Bounds are dimensionally normalized for the three integrals.
        scale=row["scale"]
        assert np.max(np.abs(integral-confirm)/np.array([scale*scale,scale,1.]))<1e-9,(
            row["key"],"quadrature convergence",integral,confirm)
        assert abs(confirm[2])<1e-9,(row["key"],"torus total Gaussian curvature",confirm)
        cache[key]=confirm
    area,mean,gauss=cache[key]
    restored_props=GProp_GProps();BRepGProp.SurfaceProperties_s(restored_shape,restored_props,1e-10,False)
    restored_error=abs(restored_props.Mass()-area)/area
    native_restored_error=abs(row["native_restored_area"]-area)/area
    assert max(restored_error,native_restored_error)<1e-7,(row["key"],restored_error,native_restored_error)
    expected_area=area+distance*mean+distance**2*gauss
    expected_volume=abs(distance*area+distance**2/2*mean+distance**3/3*gauss)
    props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
    error=abs(props.Mass()-expected_area)/expected_area
    native_error=abs(row["native_area"]-expected_area)/expected_area
    volume=GProp_GProps();BRepGProp.VolumeProperties_s(layer,volume,1e-10,True,False)
    volume_error=abs(volume.Mass()-expected_volume)/expected_volume
    native_volume_error=abs(row["native_volume"]-expected_volume)/expected_volume
    assert max(error,native_error,volume_error,native_volume_error)<1e-7,(
        row["key"],error,native_error,volume_error,native_volume_error)
    report.append(dict(key=row["key"],valid=True,max_offset_error=max(errors),
                       relative_area_error=error,native_relative_area_error=native_error,
                       max_restoration_error=max(restoration_errors),
                       restored_relative_area_error=restored_error,
                       native_restored_relative_area_error=native_restored_error,
                       relative_volume_error=volume_error,native_relative_volume_error=native_volume_error,
                       expected_area=expected_area,expected_volume=expected_volume))
    print("PASS",row["key"],"area",error,"volume",volume_error,flush=True)
(out/"referee.json").write_text(json.dumps(report,indent=2)+"\n")
print("OCCT passed 24 restored fitted windows, offsets and single-solid layers")
