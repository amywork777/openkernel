"""Independent OCCT readback and analytic rational-conic Hermite oracle."""
import argparse,json,math
from pathlib import Path
import numpy as np
from scipy.interpolate import BSpline,BPoly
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
p.add_argument("--output",default=".referee/periodic-sheet-blends")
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
    derivative=(numerator(u,nu=1)-point*weight(u,nu=1))/w
    second=(numerator(u,nu=2)-point*weight(u,nu=2)-2*derivative*weight(u,nu=1))/w
    return point,derivative*(-1 if reverse else 1),second
def affine_coefficients(mode):
    # Each column is centre, first ring axis, or second ring axis.
    c=np.zeros((6,3,3))
    c[1,0]=[0,0,3]
    c[0,1]=[1,0,0];c[0,2]=[0,1,0]
    if mode==1:
        c[1,1]=[.4,0,0];c[1,2]=[0,.4,0]
    if mode==2:
        c[2,0]=[.2,0,.1];c[3,0]=[0,-.1,0];c[5,0]=[.03,0,0]
        c[1,1]=[.2,.1,0];c[2,1]=[0,0,.05];c[3,1]=[.05,0,0];c[5,1]=[.02,0,0]
        c[0,2]=[0,.8,0];c[1,2]=[-.1,0,0];c[2,2]=[0,.1,0];c[5,2]=[0,.01,0]
    return c
def hermite(row):
    c=affine_coefficients(row["mode"])
    jets=[]
    for t in [0.,1.]:
        jets.append([np.polynomial.polynomial.polyval(t,np.polynomial.polynomial.polyder(c,order))
                     for order in range(row["order"]+1)])
    return BPoly.from_derivatives([0.,1.],jets)
def expected(row,u,t):
    h=curves[row["key"]]
    p,d,dd=[h.derivative(i)(t) for i in range(3)]
    xy,dxy,ddxy=circle(u,row["reverse"])
    base=np.array([1.,*xy]);du=np.array([0.,*dxy]);duu=np.array([0.,*ddxy])
    return np.array([base@p,du@p,base@d,duu@p,du@d,base@dd])*row["scale"]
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
    p=gp_Pnt();vectors=[gp_Vec() for _ in range(5)]
    surface.D2(u,v,p,*vectors)
    # OCP order is du,dv,duu,dvv,duv.
    values=[p,*vectors]
    return np.array([[q.X(),q.Y(),q.Z()] for q in [values[i] for i in [0,1,2,3,5,4]]])
def integrate(row,order):
    nodes,weights=np.polynomial.legendre.leggauss(order)
    area=0.
    for lo,hi in zip([0,.25,.5,.75],[.25,.5,.75,1.]):
        for i,u in enumerate((lo+hi)/2+(hi-lo)*nodes/2):
            for j,v in enumerate((1+nodes)/2):
                _,a,b,*_=expected(row,float(u),float(v))
                area+=weights[i]*weights[j]*(hi-lo)/4*np.linalg.norm(np.cross(a,b))
    return area
rows=json.loads((out/"cases.json").read_text())
assert len(rows)==24
curves={row["key"]:hermite(row) for row in rows}
report=[]
for row in rows:
    assert row["accepted"]
    shape,s=read(row["key"])
    position=derivative=seam=0.
    # Second circle parameter derivatives have distinct one-sided limits at
    # quarter knots. Check both sides rather than impose a side convention.
    us=sorted([u for u in np.linspace(0,1,65) if u not in [.25,.5,.75]]+
              [k+side*1e-8 for k in [.25,.5,.75] for side in [-1,1]])
    for u in us:
        for v in sorted(set(np.linspace(0,1,17).tolist())):
            target=np.array(expected(row,float(u),float(v)))
            actual=jet(s,float(u),float(v))
            position=max(position,float(np.linalg.norm(actual[0]-target[0])))
            derivative=max(derivative,float(np.max(np.linalg.norm(actual[1:]-target[1:],axis=1)))/row["scale"])
    for v in np.linspace(0,1,33):
        seam=max(seam,float(np.max(np.linalg.norm(jet(s,0,float(v))[:3]-jet(s,1,float(v))[:3],axis=1)))/row["scale"])
    assert position<1e-6,(row["key"],"position",position)
    assert max(derivative,seam)<1e-7,(row["key"],"jets",derivative,seam)
    area=integrate(row,12);confirm=integrate(row,16)
    assert abs(area-confirm)/confirm<1e-9,(row["key"],"quadrature")
    props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
    relative=abs(props.Mass()-confirm)/confirm
    native=abs(row["native_area"]-confirm)/confirm
    assert max(relative,native)<1e-7,(row["key"],"area",relative,native)
    if row["mode"] in [0,1]:
        taper=0 if row["mode"]==0 else .4
        exact=math.pi*(2+taper)*math.sqrt(9+taper*taper)*row["scale"]**2
        assert abs(confirm-exact)/exact<1e-9
    report.append(dict(key=row["key"],valid=True,max_position_error=position,
                       normalized_derivative_error=derivative,normalized_seam_error=seam,
                       relative_area_error=relative,native_relative_area_error=native))
    print("PASS",row["key"],"position",position,"area",relative,flush=True)
(out/"referee.json").write_text(json.dumps(report,indent=2)+"\n")
print("OCCT passed24 periodic G1/G2 Hermite ring blends")
