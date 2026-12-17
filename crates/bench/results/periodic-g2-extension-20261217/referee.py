"""Independent STEP shape, two-jet, continuation and area checks."""
import argparse,json
from pathlib import Path
import numpy as np
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.gp import gp_Pnt,gp_Vec
p=argparse.ArgumentParser();p.add_argument("--output",default=".referee/periodic-g2-extension")
out=Path(p.parse_args().output)
def read(name):
    reader=STEPControl_Reader()
    assert reader.ReadFile(str(out/name))==IFSelect_RetDone
    assert reader.TransferRoots()>0
    shape=reader.OneShape();assert BRepCheck_Analyzer(shape).IsValid(),name
    exp=TopExp_Explorer(shape,TopAbs_FACE)
    assert exp.More()
    face=TopoDS.Face_s(exp.Current());exp.Next();assert not exp.More()
    assert not TopExp_Explorer(shape,TopAbs_SOLID).More()
    surface=BRep_Tool.Surface_s(face)
    while hasattr(surface,"BasisSurface"):
        surface=surface.BasisSurface()
    return shape,face,surface
def jet(surface,u,v):
    point=gp_Pnt();du,dv,duu,dvv,duv=[gp_Vec() for _ in range(5)]
    surface.D2(u,v,point,du,dv,duu,dvv,duv)
    return np.array([[q.X(),q.Y(),q.Z()] for q in [point,du,dv,duu,dvv,duv]])
def integrate(surface,u,v,order):
    x,w=np.polynomial.legendre.leggauss(order)
    def nodes(knots,domain):
        knots=sorted(set([domain[0],domain[1]]+[t for t in knots if domain[0]<t<domain[1]]))
        return [(float((a+b)/2+(b-a)*t/2),float(weight*(b-a)/2))
                for a,b in zip(knots,knots[1:]) for t,weight in zip(x,w)]
    un=nodes([surface.UKnot(i) for i in range(1,surface.NbUKnots()+1)],u)
    vn=nodes([surface.VKnot(i) for i in range(1,surface.NbVKnots()+1)],v)
    area=0.
    point=gp_Pnt();du,dv=gp_Vec(),gp_Vec()
    for a,wu in un:
        for b,wv in vn:
            surface.D1(a,b,point,du,dv)
            area+=wu*wv*du.Crossed(dv).Magnitude()
    return area
rows=json.loads((out/"cases.json").read_text());assert len(rows)==24
report=[]
for row in rows:
    assert row["accepted"]
    _,source,a=read(row["source"])
    shape,result,b=read(row["extended"])
    assert source.Orientation()==result.Orientation()
    assert not a.IsURational() and not a.IsVRational(),"Polynomial continuation oracle needs unit weights"
    periodic=row["periodic"]
    old=row["v"] if periodic=="u" else row["u"]
    new=row["target_v"] if periodic=="u" else row["target_u"]
    full=row["u"] if periodic=="u" else row["v"]
    position=jets=0.
    for at in np.linspace(new[0],new[1],31):
        edge=min(max(at,old[0]),old[1]);delta=at-edge
        for t in np.linspace(full[0],full[1],29):
            u,v=(t,edge) if periodic=="u" else (edge,t)
            expected=jet(a,u,v)
            point=expected[0]+delta*expected[2 if periodic=="u" else 1]+delta**2/2*expected[4 if periodic=="u" else 3]
            u,v=(t,at) if periodic=="u" else (at,t)
            actual=jet(b,u,v)
            position=max(position,float(np.linalg.norm(actual[0]-point)))
    for at in old:
        for t in np.linspace(full[0],full[1],29):
            u,v=(t,at) if periodic=="u" else (at,t)
            jets=max(jets,float(np.max(np.linalg.norm(jet(a,u,v)-jet(b,u,v),axis=1)))/row["scale"])
    assert position<1e-6,(row["key"],position)
    assert jets<1e-7,(row["key"],jets)
    area=integrate(b,row["target_u"],row["target_v"],6)
    confirm=integrate(b,row["target_u"],row["target_v"],8)
    assert abs(area-confirm)/confirm<1e-9,(row["key"],"quadrature convergence")
    props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
    occt_error=abs(props.Mass()-confirm)/confirm
    native_error=abs(row["native_area"]-confirm)/confirm
    assert max(occt_error,native_error)<1e-7,(row["key"],occt_error,native_error)
    report.append(dict(key=row["key"],valid=True,max_position_error=position,
                       normalized_jet_error=jets,relative_area_error=occt_error,
                       native_relative_area_error=native_error))
    print("PASS",row["key"],"position",position,"jets",jets,flush=True)
(out/"referee.json").write_text(json.dumps(report,indent=2)+"\n")
print("OCCT passed24 periodic G2 continuations")
