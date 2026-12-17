"""Independent normal-field point and differential-area checks in OCP."""
import argparse,json
from pathlib import Path
import warnings
from scipy.integrate import quad, IntegrationWarning
warnings.simplefilter("error", IntegrationWarning)
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID,TopAbs_REVERSED
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.gp import gp_Pnt,gp_Vec
p=argparse.ArgumentParser();p.add_argument('--output',default='.referee/fitted-field-windows')
args=p.parse_args();out=Path(args.output)
def read(name):
 r=STEPControl_Reader()
 assert r.ReadFile(str(out/name))==IFSelect_RetDone and r.TransferRoots()>0
 shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid(),name
 e=TopExp_Explorer(shape,TopAbs_FACE);faces=[]
 while e.More():faces.append(TopoDS.Face_s(e.Current()));e.Next()
 assert len(faces)==1 and not TopExp_Explorer(shape,TopAbs_SOLID).More(),name
 return shape,faces[0],BRep_Tool.Surface_s(faces[0])
def unwrap(s):
 while not hasattr(s,'NbUKnots'):s=s.BasisSurface()
 return s
def target(s,row,u,v):
 point=gp_Pnt();du,dv,duu,dvv,duv=[gp_Vec() for _ in range(5)]
 s.D2(u,v,point,du,dv,duu,dvv,duv)
 cross=du.Crossed(dv);jac=cross.Magnitude();assert jac>0
 n=cross.Multiplied(1/jac)
 nu=duu.Crossed(dv).Added(du.Crossed(duv));nv=duv.Crossed(dv).Added(du.Crossed(dvv))
 nu.Subtract(n.Multiplied(nu.Dot(n)));nu.Multiply(1/jac)
 nv.Subtract(n.Multiplied(nv.Dot(n)));nv.Multiply(1/jac)
 a,b=row['u'];c,d=row['v'];x=(u-a)/(b-a);y=(v-c)/(d-c)
 sign=-1 if row['reverse'] else 1
 distance=sign*row['scale']*(.01+.02*x+.01*y)
 dx=sign*row['scale']*.02/(b-a);dy=sign*row['scale']*.01/(d-c)
 tu=du.Added(n.Multiplied(dx)).Added(nu.Multiplied(distance))
 tv=dv.Added(n.Multiplied(dy)).Added(nv.Multiplied(distance))
 return point.Translated(n.Multiplied(distance)),tu.Crossed(tv).Magnitude()
def area(s,row,tolerance):
 def spans(direction,window):
  knot=getattr(s,direction+'Knot');count=getattr(s,'Nb'+direction+'Knots')()
  a,b=window;values=sorted(set([a,b]+[knot(i) for i in range(1,count+1) if a<knot(i)<b]))
  return list(zip(values,values[1:]))
 # Adaptive Gauss-Kronrod integration resolves sharp but regular normal
 # changes inside source spans. Confirm independently at a tighter tolerance.
 absolute=tolerance*row['scale']**2
 total=0.
 for a,b in spans('U',row['u']):
  for c,d in spans('V',row['v']):
   def integrand(u):
    return quad(lambda v: target(s,row,u,v)[1],c,d,epsabs=absolute,epsrel=tolerance,limit=200)[0]
   total+=quad(integrand,a,b,epsabs=absolute,epsrel=tolerance,limit=200)[0]
 return total
report=[]
for row in json.loads((out/'cases.json').read_text()):
 assert row['accepted']
 _,face,s=read(row['source']);shape,other,t=read(row['offset'])
 assert face.Orientation()==other.Orientation()
 s=unwrap(s);t=unwrap(t)
 assert not t.IsUPeriodic() and not t.IsVPeriodic()
 errors=[]
 for i in range(31):
  for j in range(29):
   u=row['u'][0]+(row['u'][1]-row['u'][0])*(i+.31)/31
   v=row['v'][0]+(row['v'][1]-row['v'][0])*(j+.27)/29
   errors.append(t.Value(u,v).Distance(target(s,row,u,v)[0]))
 assert max(errors)<1e-6,(row['key'],'position',max(errors))
 expected=area(s,row,1e-10);confirm=area(s,row,1e-12)
 assert abs(expected-confirm)/confirm<1e-9,(row['key'],'quadrature',expected,confirm)
 props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
 occt=abs(props.Mass()-confirm)/confirm;native=abs(row['area']-confirm)/confirm
 assert max(occt,native)<1e-7,(row['key'],'area',occt,native)
 report.append(dict(key=row['key'],valid=True,max_position_error=max(errors),relative_area_error=occt,native_relative_area_error=native))
 print('PASS',row['key'],max(errors),occt,native,flush=True)
assert len(report)==24
(out/'referee.json').write_text(json.dumps(report,indent=2)+'\n')
print('OCCT passed 24 contained fitted-support field windows')
