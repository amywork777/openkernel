"""Numerical Green integrals using only imported OCCT surfaces and pcurves."""
from OCP.BRepAdaptor import BRepAdaptor_Surface, BRepAdaptor_Curve2d, BRepAdaptor_Curve
from OCP.BRepTools import BRepTools_WireExplorer
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_WIRE, TopAbs_REVERSED
from OCP.TopoDS import TopoDS
from OCP.GeomAbs import GeomAbs_BSplineCurve, GeomAbs_BSplineSurface
from OCP.gp import gp_Pnt, gp_Vec, gp_Pnt2d, gp_Vec2d
rule=[(.09501250983763744,.1894506104550685),(.2816035507792589,.1826034150449236),(.4580167776572274,.16915651939500254),(.6178762444026438,.14959598881657673),(.755404408355003,.12462897125553387),(.8656312023878318,.09515851168249278),(.9445750230732326,.06225352393864789),(.9894009349916499,.027152459411754095)]
def gauss(f,a,b):
 mid=(a+b)/2;h=(b-a)/2
 return h*sum(w*(f(mid-h*x)+f(mid+h*x)) for x,w in rule)
def integral(f,a,b,tol=1e-9,depth=0):
 if a==b:return 0.
 whole=gauss(f,a,b);mid=(a+b)/2
 split=gauss(f,a,mid)+gauss(f,mid,b)
 if abs(split-whole)<=tol:return split
 if depth==16:raise ValueError('unconverged numerical referee integral')
 return integral(f,a,mid,tol/2,depth+1)+integral(f,mid,b,tol/2,depth+1)
def area(face):
 surface=BRepAdaptor_Surface(face);totals=[0.,0.];residual=0.
 bases=[surface.FirstUParameter(),surface.FirstVParameter()];knots=[[],[]]
 if surface.GetType()==GeomAbs_BSplineSurface:
  spline=surface.BSpline()
  knots=[[spline.UKnot(i) for i in range(1,spline.NbUKnots()+1)],
         [spline.VKnot(i) for i in range(1,spline.NbVKnots()+1)]]
 def jac(u,v):
  p=gp_Pnt();du=gp_Vec();dv=gp_Vec();surface.D1(u,v,p,du,dv)
  return du.Crossed(dv).Magnitude()
 wires=TopExp_Explorer(face,TopAbs_WIRE)
 while wires.More():
  ex=BRepTools_WireExplorer(TopoDS.Wire_s(wires.Current()),face)
  while ex.More():
   edge=ex.Current();uv=BRepAdaptor_Curve2d(edge,face);space=BRepAdaptor_Curve(edge)
   lo=uv.FirstParameter();hi=uv.LastParameter();cuts=[lo,hi]
   if uv.GetType()==GeomAbs_BSplineCurve:
    spline=uv.BSpline();cuts +=[spline.Knot(i) for i in range(1,spline.NbKnots()+1) if lo<spline.Knot(i)<hi]
   cuts=sorted(set(cuts));sign=-1 if edge.Orientation()==TopAbs_REVERSED else 1
   for axis in range(2):
    def boundary(t):
     q=gp_Pnt2d();d=gp_Vec2d();uv.D1(t,q,d);coords=[q.X(),q.Y()];rate=d.Y() if axis==0 else -d.X()
     if rate==0:return 0.
     a=bases[axis];b=coords[axis];direction=1 if b>=a else -1
     a,b=min(a,b),max(a,b);stops=[a]+[k for k in knots[axis] if a<k<b]+[b]
     f=(lambda x:jac(x,coords[1])) if axis==0 else (lambda x:jac(coords[0],x))
     return direction*rate*sum(integral(f,x,y,1e-10) for x,y in zip(stops,stops[1:]))
    totals[axis]+=sign*sum(integral(boundary,a,b,1e-8) for a,b in zip(cuts,cuts[1:]))
   for i in range(17):
    t=lo+(hi-lo)*i/16;q=uv.Value(t)
    residual=max(residual,space.Value(t).Distance(surface.Value(q.X(),q.Y())))
   ex.Next()
  wires.Next()
 return {'u_primitive_area_mm2':abs(totals[0]),'v_primitive_area_mm2':abs(totals[1]),'max_pcurve_residual_mm':residual}
if __name__=='__main__':
 from OCP.STEPControl import STEPControl_Reader
 from OCP.TopAbs import TopAbs_FACE
 import json
 r=STEPControl_Reader();r.ReadFile('.referee/chart-crossings/crossings-perforated-ribbon.step');r.TransferRoots();ex=TopExp_Explorer(r.OneShape(),TopAbs_FACE);values=[]
 while ex.More():
  v=area(TopoDS.Face_s(ex.Current()));values.append(v);print(json.dumps(v),flush=True);ex.Next()
 print('sum',sum(v['u_primitive_area_mm2'] for v in values),sum(v['v_primitive_area_mm2'] for v in values))
