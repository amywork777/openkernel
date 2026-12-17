"""Independent OCCT readback and analytic rational-conic sweep oracle."""
import argparse,json,math
from pathlib import Path
import numpy as np
from scipy.interpolate import BSpline
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID,TopAbs_EDGE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt,gp_Vec
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/periodic-sheet-sweeps")
out=Path(p.parse_args().output)
# Standard exact rational quadratic unit circle, evaluated by SciPy rather
# than OpenKernel. Its normalized parameter has four equal quarter spans.
knots=[0.]*3+[.25]*2+[.5]*2+[.75]*2+[1.]*3
weights=np.array([1.,math.sqrt(.5),1.,math.sqrt(.5),1.,math.sqrt(.5),1.,math.sqrt(.5),1.])
controls=np.array([[1,0],[1,1],[0,1],[-1,1],[-1,0],[-1,-1],[0,-1],[1,-1],[1,0]])
numerator=BSpline(knots,controls*weights[:,None],2)
weight=BSpline(knots,weights,2)
def circle(u,reverse):
    u=1-u if reverse else u
    w=weight(u);n=numerator(u)
    point=n/w
    derivative=(numerator.derivative()(u)*w-n*weight.derivative()(u))/(w*w)
    return point,derivative*(-1 if reverse else 1)
def expected(row,u,t):
    xy,dxy=circle(u,row["reverse"])
    xy=xy*np.array([1.,.7 if row["mode"]==2 else 1.])
    dxy=dxy*np.array([1.,.7 if row["mode"]==2 else 1.])
    angle=.4*t if row["mode"]==2 else 0.
    omega=.4 if row["mode"]==2 else 0.
    cs,sn=math.cos(angle),math.sin(angle)
    rotation=np.array([[cs,-sn],[sn,cs]])
    ab=rotation@xy;dab=rotation@dxy
    scale=1.+.3*t if row["mode"] else 1.
    ds=.3 if row["mode"] else 0.
    vel=ds*ab+scale*omega*np.array([-ab[1],ab[0]])
    if row["curved"]:
        radial=np.array([math.cos(.6*t),math.sin(.6*t),0.])
        tangent=np.array([-math.sin(.6*t),math.cos(.6*t),0.])
        z=np.array([0.,0.,1.])
        point=(6.+scale*ab[1])*radial+scale*ab[0]*z
        du=scale*(dab[1]*radial+dab[0]*z)
        dv=vel[1]*radial+(6.+scale*ab[1])*.6*tangent+vel[0]*z
    else:
        point=np.array([*(scale*ab),3.*t])
        du=np.array([*(scale*dab),0.])
        dv=np.array([*vel,3.])
    return np.array([point,du,dv])*row["scale"]
def read(key):
    r=STEPControl_Reader()
    assert r.ReadFile(str(out/f"{key}.step"))==IFSelect_RetDone
    # The Rust exporter declares metres; keep OCP values in metres too.
    r.SetSystemLengthUnit(1000.)
    assert r.TransferRoots()>0
    shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid(),key
    e=TopExp_Explorer(shape,TopAbs_FACE);assert e.More()
    face=TopoDS.Face_s(e.Current());e.Next();assert not e.More()
    assert not TopExp_Explorer(shape,TopAbs_SOLID).More()
    e=TopExp_Explorer(face,TopAbs_EDGE);count=0
    while e.More():
        # OCCT may add a repeated chart seam while healing STEP. It is not
        # a physical boundary and is identified from its two face pcurves.
        edge=TopoDS.Edge_s(e.Current())
        if not BRep_Tool.IsClosed_s(edge,face):count+=1
        e.Next()
    assert count==2,(key,"physical boundary edges",count)
    surface=BRep_Tool.Surface_s(face)
    while hasattr(surface,"BasisSurface"):surface=surface.BasisSurface()
    return shape,surface
def jet(surface,u,v):
    p=gp_Pnt();a,b=gp_Vec(),gp_Vec()
    surface.D1(u,v,p,a,b)
    return np.array([[q.X(),q.Y(),q.Z()] for q in [p,a,b]])
def integrate(row,order):
    nodes,weights=np.polynomial.legendre.leggauss(order)
    area=0.
    for lo,hi in zip([0,.25,.5,.75],[.25,.5,.75,1.]):
        for i,u in enumerate((lo+hi)/2+(hi-lo)*nodes/2):
            for j,v in enumerate((1+nodes)/2):
                _,a,b=expected(row,float(u),float(v))
                area+=weights[i]*weights[j]*(hi-lo)/4*np.linalg.norm(np.cross(a,b))
    return area
rows=json.loads((out/"cases.json").read_text())
assert len(rows)==24
report=[]
for row in rows:
    assert row["accepted"]
    shape,s=read(row["key"])
    position=derivative=seam=0.
    for u in np.linspace(0,1,65):
        for v in sorted(set(np.linspace(0,1,20).tolist()+[.137,.413,.829])):
            target=np.array(expected(row,float(u),float(v)))
            actual=jet(s,float(u),float(v))
            position=max(position,float(np.linalg.norm(actual[0]-target[0])))
            derivative=max(derivative,float(np.max(np.linalg.norm(actual[1:]-target[1:],axis=1)))/row["scale"])
    for v in np.linspace(0,1,33):
        seam=max(seam,float(np.max(np.linalg.norm(jet(s,0,float(v))-jet(s,1,float(v)),axis=1)))/row["scale"])
    assert position<1e-6,(row["key"],"position",position)
    assert max(derivative,seam)<1e-7,(row["key"],"jets",derivative,seam)
    area=integrate(row,12);confirm=integrate(row,16)
    assert abs(area-confirm)/confirm<1e-9,(row["key"],"quadrature")
    props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
    relative=abs(props.Mass()-confirm)/confirm
    native=abs(row["native_area"]-confirm)/confirm
    assert max(relative,native)<1e-7,(row["key"],"area",relative,native)
    if row["mode"] in [0,1] and not row["curved"]:
        taper=0 if row["mode"]==0 else .3
        exact=math.pi*(2+taper)*math.sqrt(9+taper*taper)*row["scale"]**2
        assert abs(confirm-exact)/exact<1e-9
    report.append(dict(key=row["key"],valid=True,max_position_error=position,
                       normalized_derivative_error=derivative,normalized_seam_error=seam,
                       relative_area_error=relative,native_relative_area_error=native,quadrature_relative_delta=abs(area-confirm)/confirm))
    print("PASS",row["key"],"position",position,"area",relative,flush=True)
(out/"referee.json").write_text(json.dumps(report,indent=2)+"\n")
print("OCCT passed24 periodic section sweeps")
