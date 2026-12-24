"""Can the target gate accept a right ring and refuse wrong ones? argv: scratch directory, native directory.
Right rings come from original OCCT's own pipe, never from the kernel. No budget is changed."""
import json,sys
from pathlib import Path
import numpy as np
import referee as R
from OCP.STEPControl import STEPControl_Writer,STEPControl_AsIs
from OCP.gp import gp_Trsf,gp_Pnt,gp_Vec
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.BRep import BRep_Builder
from OCP.TopoDS import TopoDS_Compound
out=Path(sys.argv[1]);native=Path(sys.argv[2]);out.mkdir(parents=True,exist_ok=True);rows={r['stem']:r for r in json.loads((native/'cases.json').read_text())}
def write(shape,stem,shift=0.):
 t=gp_Trsf();t.SetScale(gp_Pnt(0,0,0),1000.) # the reader works in metres
 m=gp_Trsf();m.SetTranslation(gp_Vec(shift,0,0));shape=BRepBuilderAPI_Transform(BRepBuilderAPI_Transform(shape,m,True).Shape(),t,True).Shape()
 w=STEPControl_Writer();w.Transfer(shape,STEPControl_AsIs)
 for schema in('Ap214','Ap242'):w.Write(str(out/f'{stem}-{schema}.step'))
def samples(stem):
 """The referee's own reference stands in for the native samples and area of a foreign ring."""
 p,_=R.expected(rows[stem],R.examine(out/f'{stem}-Ap214.step',rows[stem])[3]);(out/f'{stem}.samples.json').write_text(json.dumps(p.reshape(-1,3).tolist()))
def verdict(name,row,want,part=''):
 area=R.reference(R.key(row))['area'];row=dict(row,accepted=True,problems=0,native_area=area*row['scale']**2,exchange_error=None);e=R.judge(out,row,area)[0]
 ok=e['accepted']==want and part in str(e.get('failure',''));results.append(ok);print('ok ' if ok else 'BAD',name,'accepted' if e['accepted'] else e['failure'],{k:v for k,v in e.items() if k.endswith('_error') or k=='faces'},flush=True)
results=[]
for path in('circle','ellipse','spline'):
 stem=f'{path}-bend-1-false-false-whole';_,s=R.pipe_shape((path,'bend',False));write(s,stem);samples(stem);verdict('OCCT '+path,rows[stem],True)
stem='ellipse-bend-1-false-false-whole';_,s=R.pipe_shape(('ellipse','bend',False));write(s,stem,1e-5);verdict('moved by 1e-5',rows[stem],False,'position budget')
_,s=R.pipe_shape(('ellipse','arc',False));write(s,stem);verdict('other profile',rows[stem],False,'budget')
stem='rounded-arc-1-false-false-whole';_,s=R.pipe_shape(('rounded','arc',False));write(s,stem);verdict('OCCT rounded, several faces',rows[stem],True)
write(s,stem,1e-5);verdict('rounded moved by 1e-5',rows[stem],False,'position budget')
faces=R.entities(s,R.TopAbs_FACE);c=TopoDS_Compound();b=BRep_Builder();b.MakeCompound(c);[b.Add(c,f) for f in faces[1:]];write(c,stem);verdict('rounded with a face missing',rows[stem],False,'rims')
for name,part in(('ellipse','physical edges'),('rounded','rims')): # an open half offered as the whole ring
 stem=f'{name}-arc-1-false-false-whole'
 for schema in('Ap214','Ap242'):(out/f'{stem}-{schema}.step').write_bytes((native/f'{name}-arc-1-false-false-first-{schema}.step').read_bytes())
 verdict('open half of '+name,rows[stem],False,part)
print(f'{sum(results)}/{len(results)} as intended');sys.exit(not all(results))
