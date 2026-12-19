"""Independent polynomial/SciPy input identities and OCCT trimmed-fill referee."""
import argparse,json
from pathlib import Path
import numpy as np
from numpy.polynomial import polynomial as poly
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
p=argparse.ArgumentParser();p.add_argument('--output',default='.referee/refined-fill-jets');p.add_argument('--analytic-only',action='store_true');args=p.parse_args();out=Path(args.output)
def cross2(a,b):return a[0]*b[1]-a[1]*b[0]
def derivative(c,d):
 result=np.zeros_like(c)
 for axis,factor in enumerate(d):
  a=poly.polyder(c,axis=axis);slices=[slice(None)]*c.ndim;slices[axis]=slice(0,a.shape[axis]);result[tuple(slices)]+=factor*a
 return result
def coefficients(rational):
 w=np.zeros((4,4,3));w[0,0,0]=1.
 if rational:w[1,0,0]=.1;w[0,1,0]=.15;w[1,1,0]=.05
 n=np.zeros_like(w);n[1:,:,0]=w[:-1,:,0];n[:,1:,1]=w[:,:-1,0]
 for i,j,c in [(2,0,.15),(0,2,.1),(1,1,.05),(3,2,.02),(2,3,.015)]:n[i,j,2]=c
 return n,w
def oracle(row):
 n,w=coefficients(row['rational'])
 def fields(c):
  u=derivative(c,(1,0));v=derivative(c,(0,1));return [c,u,v,derivative(u,(1,0)),derivative(u,(0,1)),derivative(v,(0,1))]
 nf,wf=fields(n),fields(w)
 def evaluate(u,v):
  nn=np.array([poly.polyval2d(u,v,c) for c in nf]);ww=np.array([poly.polyval2d(u,v,c)[0] for c in wf]);q=nn[0]/ww[0]
  du=(nn[1]-q*ww[1])/ww[0];dv=(nn[2]-q*ww[2])/ww[0]
  duu=(nn[3]-2*du*ww[1]-q*ww[3])/ww[0];duv=(nn[4]-du*ww[2]-dv*ww[1]-q*ww[4])/ww[0];dvv=(nn[5]-2*dv*ww[2]-q*ww[5])/ww[0]
  return np.array([q,du,dv,duu,duv,dvv])*row['scale']
 return evaluate

def input_check(row):
 polygon=np.array(row['polygon']);n,w=coefficients(row['rational']);gauge=.03+2.5*(row['order']-1) if row['rational'] else 1.;maximum=0.
 assert len(row['inputs'])==len(polygon)
 for edge,curves in enumerate(row['inputs']):
  a=polygon[edge];b=polygon[(edge+1)%len(polygon)];delta=b-a;normal=(-delta[1],delta[0])
  assert all(cross2(delta,p-a)>1e-12 for j,p in enumerate(polygon) if j not in [edge,(edge+1)%len(polygon)])
  for name,base,scale in [('numerator',n,gauge*row['scale']),('weight',w,gauge)]:
   assert len(curves[name])==row['order']+1
   for order,curve in enumerate(curves[name]):
    c=base.copy()
    for _ in range(order):c=derivative(c,normal)
    c1=derivative(c,delta);cc=[c,c1,derivative(c1,delta)]
    spline=BSpline(curve['knots'],curve['points'],curve['degree']);lo,hi=curve['domain'];width=hi-lo
    ts=list(np.linspace(0,1,129))
    for knot in curve['knots']:
     t=(knot-lo)/width
     if 0<t<1:ts.extend([t-1e-8,t,t+1e-8])
    for t in ts:
     u,v=a+delta*t
     for k in range(3):
      got=spline(lo+width*t,nu=k)*width**k if k<=curve['degree'] else np.zeros(3)
      want=poly.polyval2d(u,v,cc[k])*scale;error=np.linalg.norm(got-want)/scale
      assert np.isfinite(error);maximum=max(maximum,float(error))
 assert maximum<1e-7,(row['key'],'input field identities',maximum)
 return maximum

def integrate(expected,polygon,order):
 nodes,weights=np.polynomial.legendre.leggauss(order);nodes=(nodes+1)/2;weights=weights/2;area=0.;a=np.array(polygon[0])
 for k in range(1,len(polygon)-1):
  b=np.array(polygon[k]);c=np.array(polygon[k+1]);det=float(cross2(b-a,c-a));assert det>0
  for i,s in enumerate(nodes):
   for j,t in enumerate(nodes):
    u,v=a+s*(b-a)+(1-s)*t*(c-a);_,du,dv,*_=expected(float(u),float(v));area+=weights[i]*weights[j]*(1-s)*det*np.linalg.norm(np.cross(du,dv))
 return area

def read(row):
 r=STEPControl_Reader();assert r.ReadFile(str(out/(row['key']+'.step')))==IFSelect_RetDone;r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0
 shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid();assert not TopExp_Explorer(shape,TopAbs_SOLID).More();e=TopExp_Explorer(shape,TopAbs_FACE);assert e.More();face=TopoDS.Face_s(e.Current());e.Next();assert not e.More()
 e=TopExp_Explorer(face,TopAbs_EDGE);count=0
 while e.More():count+=not BRep_Tool.IsClosed_s(TopoDS.Edge_s(e.Current()),face);e.Next()
 assert count==len(row['polygon']),(row['key'],count)
 s=BRep_Tool.Surface_s(face)
 while hasattr(s,'BasisSurface'):s=s.BasisSurface()
 assert s.Bounds()==(0.,1.,0.,1.)
 return shape,s

def jet(s,u,v):
 p=gp_Pnt();vecs=[gp_Vec() for _ in range(5)];s.D2(u,v,p,*vecs);items=[p,*vecs];return np.array([[q.X(),q.Y(),q.Z()] for q in [items[i] for i in [0,1,2,3,5,4]]])
rows=json.loads((out/'cases.json').read_text());assert len(rows)==24;report=[]
for row in rows:
 inputs=input_check(row);expected=oracle(row);low=integrate(expected,row['polygon'],12);area=integrate(expected,row['polygon'],20);convergence=abs(low/area-1.);assert convergence<1e-9,(row['key'],'quadrature',convergence)
 entry=dict(key=row['key'],input_normalized_error=inputs,analytic_area=area,quadrature_relative_delta=convergence)
 if not args.analytic_only:
  assert row['accepted'];shape,s=read(row);samples=[(u,v) for u in np.linspace(0,1,65) for v in np.linspace(0,1,65)];polygon=np.array(row['polygon'])
  for edge,curves in enumerate(row['inputs']):
   a=polygon[edge];delta=polygon[(edge+1)%len(polygon)]-a;ts=list(np.linspace(0,1,129))
   for curve in curves['numerator']+curves['weight']:
    lo,hi=curve['domain']
    for k in curve['knots']:
     t=(k-lo)/(hi-lo)
     if 0<t<1:ts.extend([t-1e-8,t,t+1e-8])
   samples.extend(a+delta*t for t in ts)
  position=derivative_error=0.
  for u,v in samples:
   delta=np.linalg.norm(jet(s,float(u),float(v))-expected(float(u),float(v)),axis=1);assert np.isfinite(delta).all();position=max(position,float(delta[0]));derivative_error=max(derivative_error,float(max(delta[1:]))/row['scale'])
  assert position<1e-6 and derivative_error<1e-7,(row['key'],position,derivative_error)
  areas=[]
  for eps in [1e-18,1e-22]:
   props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,eps,False);areas.append(props.Mass())
  occt_delta=abs(areas[1]/areas[0]-1.);assert occt_delta<1e-9,(row['key'],'OCCT quadrature',occt_delta)
  assert len(row['native_areas'])==3 and np.isfinite(row['native_areas']).all()
  relative=abs(areas[1]/area-1.);native=max(abs(x/area-1.) for x in row['native_areas']);assert max(relative,native)<1e-7,(row['key'],'area',relative,native)
  entry.update(valid=True,max_position_error=position,normalized_jet_error=derivative_error,relative_area_error=relative,native_relative_area_error=native,occt_quadrature_relative_delta=occt_delta)
 report.append(entry);print('PASS',row['key'],entry,flush=True)
(out/('analytic-baseline.json' if args.analytic_only else 'referee.json')).write_text(json.dumps(report,indent=2)+'\n');print('Completed 24 independent refined-jet fills')
