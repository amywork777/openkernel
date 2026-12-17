import math,json,sys,time
from OCP.gp import gp_Pnt
from OCP.BRepPrimAPI import BRepPrimAPI_MakeSphere
from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse,BRepAlgoAPI_Common
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_EDGE,TopAbs_FACE
from OCP.BRep import BRep_Tool
from OCP.TopoDS import TopoDS
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
mode=int(sys.argv[1]);n=int(sys.argv[2]);balls=[]
for i in range(n):
 a=math.tau*i/n;d=3*(1+.15*math.sin(i*1.7+.4));r=math.sqrt(64+d*d)
 balls.append(BRepPrimAPI_MakeSphere(gp_Pnt(math.cos(a)*d,math.sin(a)*d,0),r).Shape())
def op(cls,a,b):
 r=cls(a,b);assert r.IsDone();return r.Shape()
u=lambda a,b:op(BRepAlgoAPI_Fuse,a,b)
i=lambda a,b:op(BRepAlgoAPI_Common,a,b)
from functools import reduce
s=[lambda:reduce(i,balls[2:],u(balls[0],balls[1])),lambda:i(reduce(u,balls[:n//2]),reduce(u,balls[n//2:])),lambda:u(reduce(i,balls[:n//2]),reduce(i,balls[n//2:]))][mode]()
print(json.dumps({'mode':mode,'input_valid':BRepCheck_Analyzer(s).IsValid()}),flush=True)
f=BRepFilletAPI_MakeFillet(s);faces=TopExp_Explorer(s,TopAbs_FACE);unique=[];seams=[];face_count=0
while faces.More():
 face=TopoDS.Face(faces.Current());face_count+=1;edges=TopExp_Explorer(face,TopAbs_EDGE)
 while edges.More():
  e=TopoDS.Edge(edges.Current())
  if not any(e.IsSame(other) for other in unique):unique.append(e)
  if BRep_Tool.IsClosed_s(e,face):seams.append(e)
  edges.Next()
 faces.Next()
selected=[e for e in unique if not any(e.IsSame(other) for other in seams)]
for e in selected:f.Add(.2,e)
n=len(selected)
p=GProp_GProps();BRepGProp.VolumeProperties_s(s,p,Eps=1e-10)
print(json.dumps({'input_faces':face_count,'input_volume':p.Mass(),'unique_edges':len(unique),'sharp_edges':n,'contours':f.NbContours()}),flush=True)
start=time.monotonic();f.Build();out={'mode':mode,'edges':n,'done':f.IsDone(),'seconds':time.monotonic()-start}
if f.IsDone():
 shape=f.Shape();p=GProp_GProps();BRepGProp.VolumeProperties_s(shape,p,Eps=1e-10);out.update(valid=BRepCheck_Analyzer(shape).IsValid(),volume=p.Mass())
print(json.dumps(out),flush=True)
