"""Independent volume checks for the eleven original imported Boolean failures."""
import json,hashlib,subprocess
from pathlib import Path
import OCP
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID
from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse,BRepAlgoAPI_Common,BRepAlgoAPI_Cut
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
root=Path('.referee/intersection-recovery');final=root/'import-final26';out=root/'independent-recovered26';out.mkdir(exist_ok=True)
cache=Path('/Users/amyzhou/.codex/worktrees/a7ce/openkernel/.referee/import-corpus')
plan=json.loads((final/'plan.json').read_text());files={x['id']:x for x in plan['files']}
old=json.loads((root/'integrated-baseline/results.json').read_text());wanted=[(r['id'],r['tool'],r['operation']) for r in old['rows'] if r['status']!='pass']
native=json.loads((final/'results.json').read_text());rows={(r['id'],r['tool'],r['operation']):r for r in native['rows']};assert len(wanted)==11 and all(rows[k]['status']=='pass' for k in wanted)
exe=final/'frozen-01'
def read(path):
 r=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M');assert r.ReadFile(str(path))==IFSelect_RetDone;assert r.TransferRoots()>0
 walk=TopExp_Explorer(r.OneShape(),TopAbs_SOLID);solids=[]
 while walk.More():solids.append(walk.Current());walk.Next()
 assert len(solids)==1,(str(path),len(solids));return solids[0]
def mass(shape):
 p=GProp_GProps();BRepGProp.VolumeProperties_s(shape,p,Eps=1e-12);return p.Mass()
references={};tools={};receipt={'ocp_version':getattr(OCP,'__version__','unknown'),'selection':'the eleven errors in the unchanged integrated baseline','denominator':11,'comparison':'OCCT on original cached STEP versus OpenKernel after registered native healing; exact native tool STEP; not native result STEP readback','native_executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'inputs':{},'rows':[]}
for model,tool in sorted(set((m,t) for m,t,_ in wanted)):
 f=files[model];path=cache/f['file'];assert hashlib.sha256(path.read_bytes()).hexdigest()==f['sha256']
 directory=out/(model+'-'+tool);directory.mkdir(exist_ok=True)
 r=subprocess.run([str(exe),str(path),tool,'union',str(directory)],capture_output=True,text=True,timeout=45)
 (directory/'native.log').write_text(r.stdout+r.stderr);assert r.returncode==0 and (directory/'tool.step').exists()
 tools[(model,tool)]=read(directory/'tool.step')
 if model not in references:
  references[model]=read(path);valid=BRepCheck_Analyzer(references[model]).IsValid();assert valid
  receipt['inputs'][model]={'sha256':f['sha256'],'occt_valid':valid,'occt_original_volume':mass(references[model]),'native_healed_volume':rows[(model,tool,'union')]['input']['input_volume']}
for model,tool,op in wanted:
 cls={'union':BRepAlgoAPI_Fuse,'intersection':BRepAlgoAPI_Common,'difference':BRepAlgoAPI_Cut}[op]
 result=cls(references[model],tools[(model,tool)]);assert result.IsDone();shape=result.Shape();volume=mass(shape);expected=rows[(model,tool,op)]['result']['volume']
 row={'id':model,'tool':tool,'operation':op,'valid':BRepCheck_Analyzer(shape).IsValid(),'occt_volume':volume,'native_volume':expected,'absolute_difference':abs(volume-expected),'relative_difference':abs(volume-expected)/max(abs(volume),1e-30)}
 receipt['rows'].append(row);(out/'results.json').write_text(json.dumps(receipt,indent=2)+'\n');print(model,tool,op,row['valid'],row['relative_difference'],flush=True)
assert all(r['valid'] for r in receipt['rows'])
