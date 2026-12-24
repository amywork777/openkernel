"""DIAGNOSTIC, not the frozen gate's own result. The frozen fixture writes STEP and XT only for bodies of one
face, so its referee finds no files for the eight split rounded rings. This folder is the frozen fixture's output
with those files linked in from the supplement fixture: same source, same build, same inputs. The unchanged
referee is then run on it. argv: run folder."""
import json,os,sys
from pathlib import Path
W=Path(sys.argv[1]).resolve();out=W/'assembled';out.mkdir();added=[]
rows={r['stem']:r for r in json.loads((W/'supplement/cases.json').read_text())}
for p in (W/'frozen').iterdir():
 if p.name!='referee.json':os.symlink(p,out/p.name)
for r in json.loads((W/'frozen/cases.json').read_text()):
 if r['kind']=='target' and r['path']=='rounded':
  s=r['stem'];n=json.loads((W/f'supplement/{s}-native.json').read_text());assert n['area']==r['native_area'] and rows[s]['counts']==r['counts'] and rows[s]['export_error'] is None,s
  for x in('-Ap214.step','-Ap242.step','.x_t'):assert not (out/(s+x)).exists();os.symlink(W/'supplement'/(s+x),out/(s+x));added.append(s+x)
print('linked in',len(added),added)
