"""Independent dense one-sided diagnosis; this reports failures, not a green gate."""
import argparse,json
from pathlib import Path
import numpy as np
from scipy.interpolate import BSpline
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.gp import gp_Pnt,gp_Vec
p=argparse.ArgumentParser();p.add_argument('--output',default='.referee/knot-conditioning');args=p.parse_args();out=Path(args.output)
def spline(c):
 w=np.array(c['weights']);return BSpline(c['knots'],np.array(c['points'])*w[:,None],c['degree']),BSpline(c['knots'],w,c['degree'])
def jet(pair,u):
 n,w=pair;q=n(u)/w(u);d=(n(u,nu=1)-q*w(u,nu=1))/w(u);dd=(n(u,nu=2)-2*d*w(u,nu=1)-q*w(u,nu=2))/w(u);return np.array([q,d,dd])
def occt(key):
 r=STEPControl_Reader();assert r.ReadFile(str(out/(key+'.step')))==IFSelect_RetDone;r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0
 face=TopoDS.Face_s(TopExp_Explorer(r.OneShape(),TopAbs_FACE).Current());s=BRep_Tool.Surface_s(face)
 while hasattr(s,'BasisSurface'):s=s.BasisSurface()
 return s
def d2(s,u,v):
 p=gp_Pnt();vec=[gp_Vec() for _ in range(5)];s.D2(u,v,p,*vec);return np.array([[q.X(),q.Y(),q.Z()] for q in [p,vec[0],vec[2]]])
report=[]
for row in json.loads((out/'native.json').read_text()):
 base=spline(row['stages'][0]['curve']);stages=[]
 for stage in row['stages']:
  sc=spline(stage['curve']);worst=[dict(error=0.) for _ in range(3)];native=[dict(error=0.) for _ in range(3)]
  for observation in stage['observations']:
   u=observation['u'];expected=jet(base,u);actual=jet(sc,u)
   for i in range(3):
    error=float(np.linalg.norm(actual[i]-expected[i]))
    if error>worst[i]['error']:worst[i]=dict(error=error,u=u,actual=actual[i].tolist(),expected=expected[i].tolist())
    e=observation['error'][i]
    if e>native[i]['error']:native[i]=dict(error=e,u=u)
  stages.append(dict(stage=stage['stage'],samples=len(stage['observations']),scipy_max=worst,native_max=native))
 s=occt(row['key']);worst=[dict(error=0.) for _ in range(3)]
 for observation in row['stages'][0]['observations']:
  u=observation['u']
  for v in [0.,.5,1.]:
   expected=jet(base,u);expected[0,2]+=3*v;actual=d2(s,u,v)
   for i in range(3):
    error=float(np.linalg.norm(actual[i]-expected[i]))
    if error>worst[i]['error']:worst[i]=dict(error=error,u=u,v=v,actual=actual[i].tolist(),expected=expected[i].tolist())
 report.append(dict(key=row['key'],knots=row['knots'],stages=stages,occt_max=worst,native_xt=row['xt']))
# A real nearby pair cannot be indiscriminately snapped: between its two
# C1 knots the two original quadratic pieces have different second jets.
a=.5;b=.5+2e-10;u=(a+b)/2
points=np.array([[0,0,0],[.2,200,0],[.8,-100,0],[1,0,0]])
x=BSpline([0,0,0,a,1,1,1],points,2);y=BSpline([0,0,0,b,1,1,1],points,2)
control=dict(knots=[a,b],u=u,position_difference=float(np.linalg.norm(x(u)-y(u))),d1_difference=float(np.linalg.norm(x(u,nu=1)-y(u,nu=1))),d2_difference=float(np.linalg.norm(x(u,nu=2)-y(u,nu=2))))
result=dict(source='991b20dce24997dddcc2677e52a38a8c60851f38',status='diagnostic_not_green_validation',normalized_jet_limit=1e-7,cases=report,true_distinct_knot_snapping_counterexample=control)
(out/'diagnosis.json').write_text(json.dumps(result,indent=2)+'\n')
for row in report:
 print(row['key'],'OCCT maximum D2',row['occt_max'][2])
 for stage in row['stages']:print(stage['stage'],'native',stage['native_max'][2],'SciPy',stage['scipy_max'][2])
print('True nearby-knot counterexample',control)
