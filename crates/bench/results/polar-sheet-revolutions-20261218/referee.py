"""Independent analytic-area and OCCT STEP checks for the frozen pole-ending profiles."""
import argparse,json,math
from pathlib import Path
from scipy.integrate import quad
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
    r=row['scale'];h=.6 if row['mode']==1 else 1.
    end=math.pi/2 if row['mode']==2 else math.pi
    fun=lambda t: 2*math.pi*r*r*math.sin(t)*math.sqrt(math.cos(t)**2+h*h*math.sin(t)**2)
    a=quad(fun,0,end,epsabs=1e-13*r*r,epsrel=1e-11)[0]
    b=quad(fun,0,end,epsabs=1e-14*r*r,epsrel=1e-12)[0]
    assert abs(a-b)/b < 1e-9
    result=dict(key=row['key'],expected_area=b,expected_edges=int(row['mode']==2))
    native=row.get('native_success',False) and row.get('valid',False)
    result['native_area_error']=abs(row.get('area',math.inf)/b-1)
    native=native and result['native_area_error']<1e-7 and row.get('edges')==result['expected_edges'] and row.get('vertices')==0
    result['native_accepted']=native
    reader=STEPControl_Reader()
    path=out/(row['key']+'.step')
    if path.exists() and reader.ReadFile(str(path))==IFSelect_RetDone:
        reader.TransferRoots()
        shape=reader.OneShape()
        result['occt_valid']=BRepCheck_Analyzer(shape).IsValid()
        props=GProp_GProps()
        BRepGProp.SurfaceProperties_s(shape,props)
        result['occt_area_error']=abs(props.Mass()/b-1)
    else:
        result['occt_valid']=False
        result['occt_area_error']=math.inf
    result['accepted']=native and result['occt_valid'] and result['occt_area_error']<1e-7
    results.append(result)
(out/'referee.json').write_text(json.dumps(results,indent=2)+'\n')
print(json.dumps(dict(cases=len(results),native=sum(r['native_accepted'] for r in results),
                     occt_valid=sum(r['occt_valid'] for r in results),accepted=sum(r['accepted'] for r in results))))
if not args.record_baseline:
    assert all(r['accepted'] for r in results)
