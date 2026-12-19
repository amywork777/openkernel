"""Independent analytic-area and OCCT STEP checks for the frozen pole-ending profiles."""
import argparse,json,math
from pathlib import Path
from scipy.integrate import quad
from scipy.interpolate import BSpline
from scipy.spatial.transform import Rotation
import numpy as np
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
def reference(row,u,v):
    if row["transpose"]:u,v=v,u
    w=math.sqrt(.5)
    # Homogeneous conic controls, derived independently from the exact
    # quarter-circle construction, not read from native or STEP controls.
    cp=np.array([[0,1],[1,1],[1,0],[1,-1],[0,-1]],float)
    weights=np.array([1,w,1,w,1])
    knots=[0,0,0,.5,.5,1,1,1]
    if row['reverse']:v=1-v
    q=BSpline(knots,np.column_stack([cp*weights[:,None],weights]),2)(v)
    radius,height=q[:2]/q[2]
    ring=np.array([[1,0],[1,1],[0,1],[-1,1],[-1,0],[-1,-1],[0,-1],[1,-1],[1,0]])
    rw=np.array([1,w,1,w,1,w,1,w,1])
    z=BSpline([0,0,0,.25,.25,.5,.5,.75,.75,1,1,1],
              np.column_stack([ring*rw[:,None],rw]),2)(u/(2*math.pi))
    xy=z[:2]/z[2]
    point=row['scale']*np.array([radius*xy[0],radius*xy[1],height*.6])
    if row['posed']:
        point=Rotation.from_rotvec(np.array([1,2,3])/math.sqrt(14)*.7).apply(point)
        point+=row['scale']*np.array([3,-2,1])
    return point

from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
p=argparse.ArgumentParser()
p.add_argument('directory')
p.add_argument('--record-baseline',action='store_true')
args=p.parse_args()
out=Path(args.directory)
rows=json.loads((out/'native.json').read_text())
results=[]
for row in rows:
    r=row['scale'];h=.6
    end=math.pi
    fun=lambda t: 2*math.pi*r*r*math.sin(t)*math.sqrt(math.cos(t)**2+h*h*math.sin(t)**2)
    a=quad(fun,0,end,epsabs=1e-13*r*r,epsrel=1e-11)[0]
    b=quad(fun,0,end,epsabs=1e-14*r*r,epsrel=1e-12)[0]
    assert abs(a-b)/b < 1e-9
    result=dict(key=row['key'],expected_area=b,expected_edges=0)
    result['source_area_error']=abs(row['source_area']/b-1)
    assert result['source_area_error']<1e-7
    native=row.get('native_success',False) and row.get('valid',False)
    result['native_area_error']=abs(row.get('area',math.inf)/b-1)
    native=native and result['native_area_error']<1e-7 and row.get('edges')==result['expected_edges'] and row.get('vertices')==0
    result['native_geometry_accepted']=native
    native=native and row.get('step_readback',False) and row.get('xt_readback',False)
    result['native_accepted']=native
    reader=STEPControl_Reader()
    path=out/(row['key']+'-source.step')
    if path.exists() and reader.ReadFile(str(path))==IFSelect_RetDone:
        reader.SetSystemLengthUnit(1000.)
        reader.TransferRoots()
        shape=reader.OneShape()
        result['occt_valid']=BRepCheck_Analyzer(shape).IsValid()
        faces=TopExp_Explorer(shape,TopAbs_FACE)
        assert faces.More()
        surface=BRep_Tool.Surface_s(TopoDS.Face_s(faces.Current()))
        faces.Next()
        assert not faces.More()
        error=0.
        for u in np.linspace(0,1 if row['transpose'] else 2*math.pi,33):
            for v in np.linspace(0,2*math.pi if row['transpose'] else 1,33):
                point=surface.Value(float(u),float(v))
                error=max(error,float(np.linalg.norm(np.array([point.X(),point.Y(),point.Z()])-reference(row,u,v))))
        result['occt_position_error']=error
        props=GProp_GProps()
        BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
        result['occt_area_error']=abs(props.Mass()/b-1)
    else:
        result['occt_valid']=False
        result['occt_area_error']=math.inf
    if row.get('step_readback',False):
        for schema in ['Ap214','Ap242']:
            readback=STEPControl_Reader()
            assert readback.ReadFile(str(out/(row['key']+'-'+schema+'.step')))==IFSelect_RetDone
            readback.SetSystemLengthUnit(1000.)
            readback.TransferRoots()
            shape=readback.OneShape()
            assert BRepCheck_Analyzer(shape).IsValid()
            faces=TopExp_Explorer(shape,TopAbs_FACE)
            assert faces.More()
            surface=BRep_Tool.Surface_s(TopoDS.Face_s(faces.Current()))
            faces.Next()
            assert not faces.More()
            error=0.
            for u in np.linspace(0,1 if row['transpose'] else 2*math.pi,33):
                for v in np.linspace(0,2*math.pi if row['transpose'] else 1,33):
                    point=surface.Value(float(u),float(v))
                    error=max(error,float(np.linalg.norm(np.array([point.X(),point.Y(),point.Z()])-reference(row,u,v))))
            props=GProp_GProps()
            BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
            assert error<1e-6 and abs(props.Mass()/b-1)<1e-7
            result['occt_position_error']=max(result['occt_position_error'],error)
            result['occt_area_error']=max(result['occt_area_error'],abs(props.Mass()/b-1))
    result['accepted']=native and result['occt_valid'] and result['occt_area_error']<1e-7 and result['occt_position_error']<1e-6
    results.append(result)
(out/'referee.json').write_text(json.dumps(results,indent=2)+'\n')
print(json.dumps(dict(cases=len(results),native=sum(r['native_accepted'] for r in results),
                     occt_valid=sum(r['occt_valid'] for r in results),accepted=sum(r['accepted'] for r in results))))
if not args.record_baseline:
    assert all(r['accepted'] for r in results)
