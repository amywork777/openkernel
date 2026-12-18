"""Independent SciPy original-curve reversal oracle and OCCT STEP referee."""
import argparse,json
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
p=argparse.ArgumentParser();p.add_argument('--output',default='.referee/reversed-unclamped-rails');p.add_argument('--analytic-only',action='store_true');args=p.parse_args();out=Path(args.output)
def oracle(row):
 weights=np.array(row['weights']);points=np.array(row['points']);knots=np.array(row['knots']);degree=row['degree'];n=BSpline(knots,points*weights[:,None],degree);w=BSpline(knots,weights,degree);low,high=knots[degree],knots[len(points)];a,b=row['domain'];length=b-a
 def expected(u,v):
  t=low+high-(a+length*u);value=w(t);q=n(t)/value;du=(n(t,nu=1)-q*w(t,nu=1))/value;duu=(n(t,nu=2)-2*du*w(t,nu=1)-q*w(t,nu=2))/value;offset=np.array([.2,-.1,3.])*row['scale']
  return np.array([(1+.3*v)*q+v*offset,-(1+.3*v)*du*length,.3*q+offset,(1+.3*v)*duu*length**2,-.3*du*length,np.zeros(3)])
 breaks=sorted(set([0.,1.]+[(low+high-k-a)/length for k in knots if a<low+high-k<b]));return expected,breaks
def integrate(expected,breaks,order):
 nodes,weights=np.polynomial.legendre.leggauss(order);area=0.
 for lo,hi in zip(breaks[:-1],breaks[1:]):
  for i,u in enumerate((hi+lo)/2+(hi-lo)*nodes/2):
   for j,v in enumerate((1+nodes)/2):
    _,a,b,*_=expected(float(u),float(v));area+=weights[i]*weights[j]*(hi-lo)/4*np.linalg.norm(np.cross(a,b))
 return area
def read(row):
 r=STEPControl_Reader();assert r.ReadFile(str(out/(row['key']+'.step')))==IFSelect_RetDone;r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0
 shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid();assert not TopExp_Explorer(shape,TopAbs_SOLID).More();e=TopExp_Explorer(shape,TopAbs_FACE);assert e.More();face=TopoDS.Face_s(e.Current());e.Next();assert not e.More()
 e=TopExp_Explorer(face,TopAbs_EDGE);count=0
 while e.More():
  edge=TopoDS.Edge_s(e.Current());count+=not BRep_Tool.IsClosed_s(edge,face);e.Next()
 assert count==(2 if row['periodic'] else 4),(row['key'],count)
 s=BRep_Tool.Surface_s(face)
 while hasattr(s,'BasisSurface'):s=s.BasisSurface()
 assert s.Bounds()==(*row['domain'],0.,1.),s.Bounds()
 return shape,s
def jet(s,u,v):
 p=gp_Pnt();vectors=[gp_Vec() for _ in range(5)];s.D2(u,v,p,*vectors);values=[p,*vectors];return np.array([[q.X(),q.Y(),q.Z()] for q in [values[i] for i in [0,1,2,3,5,4]]])
rows=json.loads((out/'cases.json').read_text());assert len(rows)==24;report=[]
for row in rows:
 expected,breaks=oracle(row);a=integrate(expected,breaks,12);area=integrate(expected,breaks,20);convergence=abs(a-area)/area;assert convergence<1e-9,(row['key'],'quadrature',convergence)
 entry=dict(key=row['key'],analytic_area=area,quadrature_relative_delta=convergence)
 if not args.analytic_only:
  assert row['accepted'],row;assert row['reversed_domain']==[row['knots'][row['degree']],row['knots'][len(row['points'])]],row
  shape,s=read(row);position=derivative=seam=0.;a,b=row['domain'];length=b-a
  def normalized_jet(u,v):
   d=jet(s,a+length*u,v);d[1]*=length;d[3]*=length**2;d[4]*=length;return d
  us=sorted(set([u for u in np.linspace(0,1,129) if u not in breaks[1:-1]]+[.27]+[k+side*delta for k in breaks[1:-1] for side in [-1,1] for delta in [1e-6,1e-8]]))
  for u in us:
   for v in np.linspace(0,1,17):
    delta=np.linalg.norm(normalized_jet(float(u),float(v))-expected(float(u),float(v)),axis=1);position=max(position,float(delta[0]));derivative=max(derivative,float(max(delta[1:]))/row['scale'])
  if row['periodic']:
   for v in np.linspace(0,1,33):seam=max(seam,float(max(np.linalg.norm(normalized_jet(0.,float(v))[:3]-normalized_jet(1.,float(v))[:3],axis=1)))/row['scale'])
  assert position<1e-6,(row['key'],'position',position);assert max(derivative,seam)<1e-7,(row['key'],'jets',derivative,seam)
  # OCCT's reported adaptive estimate can plateau before its area is stable.
  # Use the same two stricter integrations for every case and independently
  # enforce convergence; the area comparison budget stays exactly 1e-7.
  occt_areas=[]
  for eps in [1e-18,1e-22]:
   props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,eps,False);occt_areas.append(props.Mass())
  occt_convergence=abs(occt_areas[1]/occt_areas[0]-1.)
  assert occt_convergence<1e-9,(row['key'],'OCCT quadrature convergence',occt_convergence)
  relative=abs(occt_areas[1]/area-1.);native=abs(row['native_area']/area-1.);assert max(relative,native)<1e-7,(row['key'],'area',relative,native)
  entry.update(valid=True,max_position_error=position,normalized_jet_error=derivative,normalized_seam_error=seam,relative_area_error=relative,native_relative_area_error=native,occt_quadrature_relative_delta=occt_convergence)
 report.append(entry);print('PASS',row['key'],entry,flush=True)
(out/('analytic-baseline.json' if args.analytic_only else 'referee.json')).write_text(json.dumps(report,indent=2)+'\n');print('Completed 24 independent reversed unclamped rail cases')
