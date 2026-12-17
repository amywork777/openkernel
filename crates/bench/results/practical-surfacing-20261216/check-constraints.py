"""OCCT STEP readback and independent analytic constraints, not tessellation."""
import argparse,json,math,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[4]/'python/examples'))
from practical_surface_data import sweep_point
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.gp import gp_Pnt,gp_Vec


def vec(p):return (p.X(),p.Y(),p.Z())
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def unit(a):return tuple(x/math.sqrt(dot(a,a)) for x in a)


def read(path):
    r=STEPControl_Reader();assert r.ReadFile(str(path))==IFSelect_RetDone;r.TransferRoots();shape=r.OneShape()
    surfaces=[];e=TopExp_Explorer(shape,TopAbs_FACE)
    while e.More():surfaces.append(BRep_Tool.Surface_s(TopoDS.Face_s(e.Current())));e.Next()
    e=TopExp_Explorer(shape,TopAbs_SOLID);solids=0
    while e.More():solids+=1;e.Next()
    return surfaces,{'valid':BRepCheck_Analyzer(shape).IsValid(),'faces':len(surfaces),'solids':solids}


def nearest(surfaces,p):
    candidates=[]
    for surface in surfaces:
        projection=GeomAPI_ProjectPointOnSurf(gp_Pnt(*p),surface)
        if projection.NbPoints():candidates.append((projection.LowerDistance(),surface,projection.LowerDistanceParameters()))
    return min(candidates,key=lambda a:a[0])


def contact(surfaces,p,normal,tangent=None):
    gap,s,(u,v)=nearest(surfaces,p)
    point=gp_Pnt();du=gp_Vec();dv=gp_Vec();duu=gp_Vec();dvv=gp_Vec();duv=gp_Vec()
    s.D2(u,v,point,du,dv,duu,dvv,duv)
    a,b=vec(du),vec(dv);n=unit(cross(a,b));normal=unit(normal)
    if dot(n,normal)<0:n=tuple(-x for x in n)
    angle=math.sqrt(dot(cross(n,normal),cross(n,normal)))
    curvature=None
    if tangent:
        aa,ab,bb=dot(a,a),dot(a,b),dot(b,b);at,bt=dot(a,tangent),dot(b,tangent)
        det=aa*bb-ab*ab;x=(bb*at-ab*bt)/det;y=(aa*bt-ab*at)/det
        curvature=(x*x*dot(vec(duu),n)+2*x*y*dot(vec(duv),n)+y*y*dot(vec(dvv),n))/(x*x*aa+2*x*y*ab+y*y*bb)
    return gap,angle,curvature


def panel(u,v):
    z=.2*u*u+.3*v*v+.1*u*(1-u)*v*(1-v)
    zu=.4*u+.1*(1-2*u)*v*(1-v);zv=.6*v+.1*u*(1-u)*(1-2*v)
    return (40*u,40*v,40*z),(-zu,-zv,1)


def check(directory):
    report={}
    grid=[i/37 for i in range(38)]
    for kernel in ['native','occt']:
        for name in ['guided-hood','twist-scale-sweep','adjacent-g1-fill','g2-face-bridge','imported-untrim','imported-window']:
            surfaces,row=read(directory/f'{kernel}-{name}.step');gaps=[];angles=[];curvatures=[];boundary_gaps=[]
            if name in ['guided-hood','twist-scale-sweep','imported-untrim','imported-window']:
                for u in grid:
                    for v in grid:
                        if name=='guided-hood':p=(-30+60*u,80*v,24*u*(1-u)+20*v*(1-v)+20*(1+u)*v*(v-.5)*(v-1))
                        elif name=='twist-scale-sweep':p=sweep_point(u,v)
                        else:
                            if name=='imported-window':u0,v0=.1+.8*u,.1+.8*v
                            else:u0,v0=u,v
                            p=panel(u0,v0)[0]
                        gap=nearest(surfaces,p)[0];gaps.append(gap)
                        if name=='guided-hood' and (u in (0,1) or v in (0,1)):boundary_gaps.append(gap)
            elif name=='adjacent-g1-fill':
                for t in grid:
                    for u,v in [(.25+.5*t,.25),(.75,.25+.5*t),(.75-.5*t,.75),(.25,.75-.5*t)]:
                        p,n=panel(u,v);gap,angle,_=contact(surfaces,p,n);gaps.append(gap);angles.append(angle)
            else:
                for t in grid:
                    for v in [.1,.4]:
                        u=.2+t;n=(math.cos(u)*math.cos(v),math.sin(u)*math.cos(v),math.sin(v));p=tuple(40*x for x in n)
                        tangent=(-math.cos(u)*math.sin(v),-math.sin(u)*math.sin(v),math.cos(v))
                        gap,angle,curvature=contact(surfaces,p,n,tangent);gaps.append(gap);angles.append(angle);curvatures.append(abs(curvature+1/40))
            row.update(samples=len(gaps),max_position_error_mm=max(gaps))
            if boundary_gaps:row['max_boundary_error_mm']=max(boundary_gaps)
            if angles:row['max_tangent_sine']=max(angles)
            if curvatures:row['max_normal_curvature_error_per_mm']=max(curvatures)
            row['meets_sampled_reference_budgets']=(max(gaps)<1e-6 and (not angles or max(angles)<1e-6) and (not curvatures or max(curvatures)<1e-6))
            assert row['valid'] and row['faces']==1 and row['solids']==0
            if kernel=='native':
                assert max(gaps)<1e-6
                if angles:assert max(angles)<1e-6
                if curvatures:assert max(curvatures)<1e-6
            report[f'{kernel}-{name}']=row;print(kernel,name,row,flush=True)
    (directory/'constraints.json').write_text(json.dumps(report,indent=2)+'\n')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--out',type=Path,default=Path('.referee/practical-surfacing'))
    check(parser.parse_args().out)
