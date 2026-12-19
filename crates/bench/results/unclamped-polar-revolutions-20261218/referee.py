"""Exact active-domain B-spline controls and independent STEP observations."""
import argparse,json,math
from pathlib import Path
import numpy as np
from scipy.interpolate import BSpline
from scipy.integrate import quad
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRep import BRep_Tool
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE
from OCP.TopoDS import TopoDS
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
p=argparse.ArgumentParser()
p.add_argument('directory')
p.add_argument('--baseline',action='store_true')
args=p.parse_args()
out=Path(args.directory)
rows=json.loads((out/'native.json').read_text())
refs=[]
w=math.sqrt(.5)
ring=np.array([[1,0],[1,1],[0,1],[-1,1],[-1,0],[-1,-1],[0,-1],[1,-1],[1,0]])
rw=np.array([1,w,1,w,1,w,1,w,1])
circle=BSpline([0,0,0,.25,.25,.5,.5,.75,.75,1,1,1],np.column_stack([ring*rw[:,None],rw]),2)
for row in rows:
    weight=.8 if row['rational'] else 1.
    radial={0:[-weight,1,-weight],1:[-weight,1,3],2:[3,1,-weight]}[row['mode']]
    weights=np.array([1,weight,1])
    cp=np.column_stack([radial,[2,0,-2]])*row['scale']
    spline=BSpline([-2,-1,0,1,2,3],np.column_stack([cp*weights[:,None],weights]),2)
    derivative=spline.derivative()
    def meridian(t):
        q=spline(t);d=derivative(t)
        return q[:2]/q[2],(d[:2]*q[2]-q[:2]*d[2])/q[2]**2
    def area(t):
        (r,z),(dr,dz)=meridian(t)
        assert r>=-1e-14*row['scale']
        return 2*math.pi*max(r,0)*math.hypot(dr,dz)
    a=quad(area,0,1,epsabs=1e-13*row['scale']**2,epsrel=1e-11)[0]
    b=quad(area,0,1,epsabs=1e-14*row['scale']**2,epsrel=1e-12)[0]
    assert abs(a/b-1)<1e-9
    result=dict(key=row['key'],expected_area=b,expected_edges=int(row['mode']!=0),
                quadrature_relative_delta=abs(a/b-1))
    result['native_accepted']=bool(row.get('native_success') and row.get('valid') and row.get('edges')==result['expected_edges'] and row.get('vertices')==0 and abs(row.get('area',math.inf)/b-1)<1e-7)
    reader=STEPControl_Reader()
    assert reader.ReadFile(str(out/(row['key']+'.step')))==IFSelect_RetDone
    reader.SetSystemLengthUnit(1000.)
    assert reader.TransferRoots()>0
    shape=reader.OneShape()
    result['occt_valid']=BRepCheck_Analyzer(shape).IsValid()
    faces=TopExp_Explorer(shape,TopAbs_FACE)
    assert faces.More()
    support=BRep_Tool.Surface_s(TopoDS.Face_s(faces.Current()))
    faces.Next()
    assert not faces.More()
    error=0.
    for u in np.linspace(0,2*math.pi,33):
        xy=circle(u/(2*math.pi));xy=xy[:2]/xy[2]
        for v in np.linspace(0,1,17):
            (r,z),_=meridian(1-v if row['reverse'] else v)
            expected=np.array([r*xy[0],r*xy[1],z])
            point=support.Value(float(u),float(v))
            error=max(error,float(np.linalg.norm(expected-[point.X(),point.Y(),point.Z()])))
    result['max_position_error']=error
    props=GProp_GProps()
    BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
    result['occt_area_error']=abs(props.Mass()/b-1)
    result['accepted']=result['native_accepted'] and result['occt_valid'] and error<1e-6 and result['occt_area_error']<1e-7
    refs.append(result)
    print(json.dumps(result),flush=True)
(out/'referee.json').write_text(json.dumps(refs,indent=2)+'\n')
if not args.baseline:assert len(refs)==24 and all(x['accepted'] for x in refs)
