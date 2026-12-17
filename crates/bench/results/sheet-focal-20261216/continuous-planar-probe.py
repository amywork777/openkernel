from OCP.STEPControl import STEPControl_Reader
from OCP.BRepAdaptor import BRepAdaptor_Curve,BRepAdaptor_Surface,BRepAdaptor_Curve2d
from OCP.BRepTools import BRepTools_WireExplorer
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE,TopAbs_WIRE,TopAbs_REVERSED
from OCP.TopoDS import TopoDS
from OCP.GeomAbs import GeomAbs_BSplineCurve
from OCP.gp import gp_Pnt,gp_Vec,gp_Pnt2d,gp_Vec2d
# Positive abscissae and weights of the 16-point Gauss-Legendre rule.
rule=[(.09501250983763744,.1894506104550685),(.2816035507792589,.1826034150449236),(.4580167776572274,.16915651939500254),(.6178762444026438,.14959598881657673),(.755404408355003,.12462897125553387),(.8656312023878318,.09515851168249278),(.9445750230732326,.06225352393864789),(.9894009349916499,.027152459411754095)]
def area(face):
 surface=BRepAdaptor_Surface(face);plane=surface.Plane();n=plane.Axis().Direction();o=plane.Location();total=0.;uv_total=0.;residual=0.
 wires=TopExp_Explorer(face,TopAbs_WIRE)
 while wires.More():
  ex=BRepTools_WireExplorer(TopoDS.Wire_s(wires.Current()),face)
  while ex.More():
   edge=ex.Current();c=BRepAdaptor_Curve(edge);lo=c.FirstParameter();hi=c.LastParameter();cuts=[lo,hi]
   if c.GetType()==GeomAbs_BSplineCurve:
    spline=c.BSpline();cuts +=[spline.Knot(i) for i in range(1,spline.NbKnots()+1) if lo<spline.Knot(i)<hi]
   uv=BRepAdaptor_Curve2d(edge,face)
   if uv.GetType()==GeomAbs_BSplineCurve:
    spline=uv.BSpline();cuts +=[spline.Knot(i) for i in range(1,spline.NbKnots()+1) if lo<spline.Knot(i)<hi]
   cuts=sorted(set(cuts));sign=-1 if edge.Orientation()==TopAbs_REVERSED else 1
   for a,b in zip(cuts,cuts[1:]):
    mid=(a+b)/2;h=(b-a)/2
    for x,w in rule:
     for u in [mid-h*x,mid+h*x]:
      p=gp_Pnt();d=gp_Vec();c.D1(u,p,d);v=gp_Vec(o,p);total+=sign*h*w*v.Crossed(d).Dot(gp_Vec(n))/2
      q=gp_Pnt2d();qd=gp_Vec2d();uv.D1(u,q,qd);uv_total+=sign*h*w*(q.X()*qd.Y()-q.Y()*qd.X())/2
      residual=max(residual,p.Distance(surface.Value(q.X(),q.Y())))
   ex.Next()
  wires.Next()
 return {'area':abs(total),'uv_area':abs(uv_total),'max_pcurve_residual_mm':residual}
if __name__=='__main__':
 for name in ['lower','upper']:
  r=STEPControl_Reader();r.ReadFile(f'.referee/continuous-surfaces/arrangements-{name}-inspection-plane.step');r.TransferRoots();ex=TopExp_Explorer(r.OneShape(),TopAbs_FACE);values=[]
  while ex.More():
   values.append(area(TopoDS.Face_s(ex.Current())));ex.Next()
  print(name,values,sum(v['area'] for v in values),flush=True)
