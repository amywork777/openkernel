"""Are the frozen controls also right between the frozen gate's samples? argv: frozen artifact folder, output JSON.
The frozen gate samples at multiples of 1/64, which can fall on the points a spline fit interpolates. This
reads the same files at other parameters, with the frozen reference and budgets, and changes no verdict."""
import json,sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
from nonplanar import R,STRICT,frozen,sha
from OCP.BRep import BRep_Tool
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt,gp_Vec
G=np.r_[0.,(np.arange(97)+.382)/97,1.]
def one(job):
 out,row=job;np.seterr(**STRICT);r=R.STEPControl_Reader();r.ReadFile(str(out/f"{row['stem']}-Ap214.step"));r.SetSystemLengthUnit(1000.);r.TransferRoots();f=TopoDS.Face_s(R.entities(r.OneShape(),R.TopAbs_FACE)[0]);s=BRep_Tool.Surface_s(f);flip=-1. if f.Orientation()==R.TopAbs_REVERSED else 1.
 S=R.sweep(R.key(row));u,t=np.meshgrid(G,S.a+(S.b-S.a)*G,indexing='ij');p,a,b=S(u,t);want=frozen(R.place,p,row);n=frozen(R.place,R.unit(np.cross(a,b)),row,False);q,x,y=gp_Pnt(),gp_Vec(),gp_Vec();P=np.zeros(want.shape);N=np.zeros(want.shape)
 for i,c in enumerate(G):
  for j,d in enumerate(G):s.D1(float(c),float(d),q,x,y);z=x.Crossed(y);P[i,j]=q.X(),q.Y(),q.Z();N[i,j]=z.X(),z.Y(),z.Z()
 return dict(stem=row['stem'],path=row['path'],position_error=float(np.linalg.norm(P-want,axis=-1).max()),normal_error=float(np.linalg.norm(flip*R.unit(N)-n,axis=-1).max()))
def main():
 out=Path(sys.argv[1]);pins=json.loads((R.Path(R.__file__).parent/'freeze.json').read_text())['baseline'];rows=[r for r in json.loads((out/'cases.json').read_text()) if r['kind']=='part']
 assert len(rows)==144 and all(sha(out/f"{r['stem']}-Ap214.step")==pins[f"{r['stem']}-Ap214.step"] for r in rows),'not the frozen files'
 with ProcessPoolExecutor(4) as pool:got=list(pool.map(one,[(out,r) for r in rows]))
 worst={p:{k:max(x[k] for x in got if x['path']==p) for k in('position_error','normal_error')} for p in dict.fromkeys(x['path'] for x in got)};ok=all(x['position_error']<R.NATIVE_POSITION and x['normal_error']<R.NORMAL for x in got)
 Path(sys.argv[2]).write_text(json.dumps(dict(state='passed' if ok else 'failed',script_sha256=sha(__file__),worst_by_path=worst,results=got),indent=1)+'\n');print('RESULT','passed' if ok else 'failed',json.dumps(worst,indent=1));sys.exit(not ok)
if __name__=='__main__':main()
