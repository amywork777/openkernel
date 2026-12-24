"""Version 2 of the supplement's STEP writer: every schema gets its own OCCT writer, constructed and
transferred after write.step.schema is set, and the header of the finished file is read back.
Placement and units are those of version 1, whose other code is used as committed and checked against its pins."""
import hashlib,json,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent;V1=HERE.parent/'closed-path-sheet-sweeps-supplement-20261223';V1_FREEZE='8738bd3ab49f9f9b573d46c1b9681a063190149ebe80067818b355be693d0e88'
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert sha(V1/'freeze.json')==V1_FREEZE,'version 1 freeze changed'
assert all(sha(V1/n)==h for n,h in json.loads((V1/'freeze.json').read_text())['files'].items()),'version 1 changed'
sys.dont_write_bytecode=True;sys.path.append(str(V1))
import numpy as np
import nonplanar as N # version 1
from headers import check
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.STEPControl import STEPControl_AsIs,STEPControl_Controller,STEPControl_Writer
from OCP.gp import gp_Pnt,gp_Trsf
R=N.R;SCHEMAS=(('Ap214','AP214IS',4),('Ap242','AP242DIS',5))
def export(shape,file,name,number):
 assert STEPControl_Controller.Init_s() # the parameter exists only after this
 assert Interface_Static.SetCVal_s('write.step.schema',name) and Interface_Static.CVal_s('write.step.schema')==name and Interface_Static.IVal_s('write.step.schema')==number,name
 w=STEPControl_Writer();assert w.Transfer(shape,STEPControl_AsIs)==IFSelect_RetDone,'transfer';assert w.Write(str(file))==IFSelect_RetDone,'write';check(file)
def write(shape,out,row,shift=0.):
 t=gp_Trsf();M=R.POSE.T if row['pose'] else np.eye(3);o=R.OFFSET if row['pose'] else np.zeros(3);k=row['scale']
 t.SetValues(*(float(v) for i in range(3) for v in(*(k*M[i]),o[i]+(shift if i==0 else 0.))));m=gp_Trsf();m.SetScale(gp_Pnt(0,0,0),1000.)
 shape=BRepBuilderAPI_Transform(BRepBuilderAPI_Transform(shape,t,True).Shape(),m,True).Shape()
 for schema,name,number in SCHEMAS:export(shape,out/f"{row['stem']}-{schema}.step",name,number)
def tree(folder):
 """Every STEP file under a folder, with the schema its own header declares; raises on a wrong label."""
 return {str(p.relative_to(folder)):dict(schema=check(p),sha256=sha(p)) for p in sorted(Path(folder).rglob('*.step'))}
def tally(files):return {s:sum(f['schema']==s for f in files.values()) for s in('Ap214','Ap242')}
N.write=write # also in spawned workers, which import this module again
