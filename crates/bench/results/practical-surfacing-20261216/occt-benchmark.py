"""Independent local OCCT constructions from original shared input fixtures."""
import argparse,hashlib,importlib.metadata,json,math,platform,statistics,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[4]/'python/examples'))
from practical_surface_data import hood_sections,hood_guides,support_points,NEIGHBORS,HOLE_MIDDLES,SWEEP_PROFILE,SWEEP_PATH
from OCP.gp import gp_Pnt,gp_Vec,gp_Dir,gp_Ax3
from OCP.TColgp import TColgp_Array1OfPnt,TColgp_Array2OfPnt
from OCP.Geom import Geom_BezierCurve,Geom_BezierSurface,Geom_SphericalSurface
from OCP.GeomConvert import GeomConvert
from OCP.GeomFill import GeomFill_BSplineCurves,GeomFill_CoonsStyle
from OCP.GeomAPI import GeomAPI_PointsToBSpline
from OCP.GeomAbs import GeomAbs_C0,GeomAbs_C2,GeomAbs_G1,GeomAbs_G2
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace,BRepBuilderAPI_MakeEdge,BRepBuilderAPI_MakeWire
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell,BRepOffsetAPI_MakeFilling
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_EDGE,TopAbs_FACE
from OCP.BRep import BRep_Tool
from OCP.TopoDS import TopoDS
from OCP.Law import Law_Linear
from OCP.STEPControl import STEPControl_Writer,STEPControl_AsIs,STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone


def points(values):
    a=TColgp_Array1OfPnt(1,len(values))
    for i,p in enumerate(values,1):a.SetValue(i,gp_Pnt(*p))
    return a


def curve(values):
    return GeomConvert.CurveToBSplineCurve_s(Geom_BezierCurve(points(values)))


def support():
    data=support_points();a=TColgp_Array2OfPnt(1,len(data),1,len(data[0]))
    for i,row in enumerate(data,1):
        for j,p in enumerate(row,1):a.SetValue(i,j,gp_Pnt(*p))
    return GeomConvert.SurfaceToBSplineSurface_s(Geom_BezierSurface(a))


def face(surface,u,v):
    return BRepBuilderAPI_MakeFace(surface,*u,*v,1e-8).Face()


def edge(c):return BRepBuilderAPI_MakeEdge(c).Edge()
def wire(c):return BRepBuilderAPI_MakeWire(edge(c)).Wire()


def closest_edge(f,p):
    candidates=[];ex=TopExp_Explorer(f,TopAbs_EDGE)
    while ex.More():
        e=TopoDS.Edge_s(ex.Current());c=BRepAdaptor_Curve(e)
        candidates.append((c.Value((c.FirstParameter()+c.LastParameter())/2).Distance(p),e));ex.Next()
    return min(candidates,key=lambda x:x[0])[1]


def guided_hood():
    sections=hood_sections();guides=hood_guides()
    boundaries=[curve(sections[0]),curve(guides[1]),
                curve(list(reversed(sections[-1]))),curve(list(reversed(guides[0])))]
    # OCCT's Coons constructor requires at least cubic boundary spaces.
    for boundary in boundaries:boundary.IncreaseDegree(max(3,boundary.Degree()))
    patch=GeomFill_BSplineCurves(*boundaries,GeomFill_CoonsStyle)
    return BRepBuilderAPI_MakeFace(patch.Surface(),1e-8).Face()


def twist_scale_sweep():
    spine=wire(curve(SWEEP_PATH))
    auxiliary=[(15*math.cos(math.pi*i/200),15*math.sin(math.pi*i/200),120*i/100) for i in range(101)]
    rail=GeomAPI_PointsToBSpline(points(auxiliary),3,8,GeomAbs_C2,1e-9).Curve()
    builder=BRepOffsetAPI_MakePipeShell(spine)
    builder.SetMode(wire(rail),False)
    builder.SetTolerance(1e-6,1e-8,1e-6)
    builder.SetMaxDegree(8);builder.SetMaxSegments(128)
    law=Law_Linear();law.Set(0,1,1,.6)
    builder.SetLaw(wire(curve(SWEEP_PROFILE)),law)
    builder.Build()
    if not builder.IsDone():raise ValueError('OCCT law sweep did not complete')
    return builder.Shape()


def filling():
    return BRepOffsetAPI_MakeFilling(3,15,3,False,1e-10,1e-8,1e-6,1e-6,8,32)


def adjacent_fill():
    s=support();builder=filling()
    for (u,v),(a,b) in zip(NEIGHBORS,HOLE_MIDDLES):
        f=face(s,u,v);builder.Add(closest_edge(f,s.Value(a,b)),f,GeomAbs_G1,True)
    builder.Build()
    if not builder.IsDone():raise ValueError('OCCT G1 filling did not complete')
    return builder.Shape()


def sphere_point(u,v):return (40*math.cos(u)*math.cos(v),40*math.sin(u)*math.cos(v),40*math.sin(v))


def bridge_side(u):
    def jet(v):
        sn,cs=math.sin(v),math.cos(v);r=(math.cos(u),math.sin(u),0)
        p=sphere_point(u,v);d=(-12*r[0]*sn,-12*r[1]*sn,12*cs)
        k=(-3.6*r[0]*cs,-3.6*r[1]*cs,-3.6*sn)
        return p,d,k
    p,d,k=jet(.1);q,e,l=jet(.4)
    return [p,tuple(p[i]+d[i]/5 for i in range(3)),tuple(p[i]+.4*d[i]+k[i]/20 for i in range(3)),
            tuple(q[i]-.4*e[i]+l[i]/20 for i in range(3)),tuple(q[i]-e[i]/5 for i in range(3)),q]


def curvature_bridge():
    s=Geom_SphericalSurface(gp_Ax3(gp_Pnt(0,0,0),gp_Dir(0,0,1),gp_Dir(1,0,0)),40)
    a=face(s,(.2,1.2),(-.2,.1));b=face(s,(.2,1.2),(.4,.7));builder=filling()
    builder.Add(closest_edge(a,s.Value(.7,.1)),a,GeomAbs_G2,True)
    builder.Add(closest_edge(b,s.Value(.7,.4)),b,GeomAbs_G2,True)
    for u in [.2,1.2]:builder.Add(edge(curve(bridge_side(u))),GeomAbs_C0,True)
    builder.Build()
    if not builder.IsDone():raise ValueError('OCCT G2 bridge did not complete')
    return builder.Shape()


def imported_window(surface,window):
    result=face(surface,window,window);result.Reverse();return result


def main(directory,repeats):
    directory.mkdir(parents=True,exist_ok=True)
    reader=STEPControl_Reader()
    assert reader.ReadFile(str(directory/'imported-source.step'))==IFSelect_RetDone
    reader.TransferRoots()
    explorer=TopExp_Explorer(reader.OneShape(),TopAbs_FACE)
    imported=BRep_Tool.Surface_s(TopoDS.Face_s(explorer.Current()))
    operations={'guided-hood':guided_hood,'twist-scale-sweep':twist_scale_sweep,
                'adjacent-g1-fill':adjacent_fill,'g2-face-bridge':curvature_bridge,
                'imported-untrim':lambda:imported_window(imported,(0,1)),
                'imported-window':lambda:imported_window(imported,(.1,.9))}
    report={'occt':importlib.metadata.version('cadquery-ocp'),'python':sys.version,
            'platform':platform.platform(),'repeats':repeats,'cases':{}}
    for name,operation in operations.items():
        try:
            operation();times=[]
            for _ in range(repeats):
                start=time.perf_counter();shape=operation();times.append(1000*(time.perf_counter()-start))
            valid=BRepCheck_Analyzer(shape).IsValid()
            props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-10,False)
            path=directory/f'occt-{name}.step';writer=STEPControl_Writer()
            assert writer.Transfer(shape,STEPControl_AsIs)==IFSelect_RetDone
            assert writer.Write(str(path))==IFSelect_RetDone
            row={'milliseconds':times,'median_ms':statistics.median(times),'valid':valid,
                 'area_mm2':props.Mass(),'step':path.name,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
        except Exception as e:
            row={'error':str(e),'valid':False}
        report['cases'][name]=row;print(name,json.dumps(row),flush=True)
    (directory/'occt-benchmark.json').write_text(json.dumps(report,indent=2)+'\n')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',type=Path,default=Path('.referee/practical-surfacing'))
    parser.add_argument('--repeats',type=int,default=5)
    args=parser.parse_args();main(args.out,args.repeats)
