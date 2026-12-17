"""Independent OCP STEP validity, normal-field geometry and quadrature area."""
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
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/closed-variable-fields")
args=p.parse_args();out=Path(args.output)
def count(shape,kind):
    e=TopExp_Explorer(shape,kind);n=0
    while e.More():n+=1;e.Next()
    return n
def read(name):
    r=STEPControl_Reader()
    assert r.ReadFile(str(out/name))==IFSelect_RetDone
    assert r.TransferRoots()>0
    shape=r.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(),name
    assert count(shape,TopAbs_FACE)==1 and count(shape,TopAbs_SOLID)==0,name
    return shape,TopoDS.Face_s(TopExp_Explorer(shape,TopAbs_FACE).Current())
def basis(n,t):
    return np.asarray([math.comb(n,i)*t**i*(1-t)**(n-i) for i in range(n+1)])
def grid(values,tu,tv):
    a=np.asarray(values);nu,nv=a.shape
    b,c=basis(nu-1,tu),basis(nv-1,tv)
    value=np.einsum("ik,ij,jl->kl",b,a,c)
    du=np.einsum("ik,ij,jl->kl",basis(nu-2,tu),(nu-1)*np.diff(a,axis=0),c)
    dv=np.einsum("ik,ij,jl->kl",b,(nv-1)*np.diff(a,axis=1),basis(nv-2,tv))
    return value,du/math.tau,dv/math.tau
def expected_area(row,n):
    x,w=np.polynomial.legendre.leggauss(n);t=(x+1)/2
    d,du,dv=grid(row["values"],t,t)
    sign=-1 if row["reverse"] else 1
    d*=sign;du*=sign;dv*=sign
    r=row["scale"]+d
    v=row["v"][0]+math.tau*t
    rho=3*row["scale"]+r*np.cos(v)[None,:]
    area=np.sqrt(rho*rho*(r*r+dv*dv)+r*r*du*du)
    return float(np.sum(area*w[:,None]*w[None,:])*(math.tau/2)**2)
rows=json.loads((out/"cases.json").read_text());assert len(rows)==24
report=[]
for row in rows:
    assert row["accepted"]
    _,source=read(row["source"])
    shape,offset=read(row["offset"])
    assert source.Orientation()==offset.Orientation(),row["key"]
    a,b=BRep_Tool.Surface_s(source),BRep_Tool.Surface_s(offset)
    sign=-1 if source.Orientation()==TopAbs_REVERSED else 1
    errors=[]
    for i in range(19):
        for j in range(17):
            tu,tv=(i+.31)/19,(j+.27)/17
            u=row["u"][0]+math.tau*tu;v=row["v"][0]+math.tau*tv
            values=np.asarray(row["values"])
            d=float(basis(len(values)-1,np.asarray([tu]))[:,0]@values
                    @basis(len(values[0])-1,np.asarray([tv]))[:,0])
            point,du,dv=gp_Pnt(),gp_Vec(),gp_Vec()
            a.D1(u,v,point,du,dv)
            normal=du.Crossed(dv);normal.Normalize();normal.Multiply(sign*d)
            projection=GeomAPI_ProjectPointOnSurf(point.Translated(normal),b)
            assert projection.NbPoints()>0,row["key"]
            errors.append(projection.LowerDistance())
    assert max(errors)<1e-6,(row["key"],max(errors))
    expected=expected_area(row,128);confirm=expected_area(row,160)
    assert abs(expected-confirm)/confirm<1e-11,(row["key"],"quadrature convergence")
    native_error=abs(row["native_area"]-confirm)/confirm
    assert native_error<1e-7,(row["key"],"native area",native_error)
    props=GProp_GProps()
    BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
    error=abs(props.Mass()-confirm)/confirm
    assert error<1e-7,(row["key"],"OCCT area",error)
    report.append(dict(key=row["key"],valid=True,samples=len(errors),
                       max_offset_error=max(errors),relative_area_error=error,
                       native_relative_area_error=native_error,expected_area=confirm))
(out/"referee.json").write_text(json.dumps(report,indent=2)+"\n")
print("OCCT passed 24 closed nonconstant variable-field offsets")
