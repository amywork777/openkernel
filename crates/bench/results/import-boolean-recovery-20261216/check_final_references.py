from pathlib import Path
import json,hashlib,subprocess
root=Path('.referee/intersection-recovery');old=root/'independent-recovered26';new=root/'independent-recovered27';new.mkdir(exist_ok=True)
prior=json.loads((old/'results.json').read_text());final=root/'import-final27';native=json.loads((final/'results.json').read_text());assert len(native['rows'])==72 and all(r['status']=='pass' for r in native['rows'])
rows={(r['id'],r['tool'],r['operation']):r for r in native['rows']};plan=json.loads((final/'plan.json').read_text());files={f['id']:f for f in plan['files']};cache=Path('/Users/amyzhou/.codex/worktrees/a7ce/openkernel/.referee/import-corpus')
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
receipt={'reference_mode':'Reuse independent OCCT26 results only after byte-identical original input and exact tool STEP checks; fresh native27 results','ocp_version':prior['ocp_version'],'reference_receipt_sha256':sha(old/'results.json'),'native_executable_sha256':sha(final/'frozen-01'),'denominator':11,'tools':[],'inputs':{},'rows':[]}
for model,tool in sorted(set((r['id'],r['tool']) for r in prior['rows'])):
 f=files[model];p=cache/f['file'];assert sha(p)==f['sha256']==prior['inputs'][model]['sha256'];d=new/(model+'-'+tool);d.mkdir(exist_ok=True)
 run=subprocess.run([str(final/'frozen-01'),str(p),tool,'union',str(d)],capture_output=True,text=True,timeout=45);(d/'native.log').write_text(run.stdout+run.stderr);assert run.returncode==0
 digest=sha(d/'tool.step');assert digest==sha(old/d.name/'tool.step'),f'tool changed: {d.name}'
 receipt['tools'].append(dict(id=model,tool=tool,sha256=digest));entry=dict(prior['inputs'][model]);entry['native_healed_volume']=rows[(model,tool,'union')]['input']['input_volume'];receipt['inputs'][model]=entry
for reference in prior['rows']:
 row=dict(reference);value=rows[(row['id'],row['tool'],row['operation'])]['result']['volume'];row['native_volume']=value;row['absolute_difference']=abs(value-row['occt_volume']);row['relative_difference']=row['absolute_difference']/max(abs(row['occt_volume']),1e-30);receipt['rows'].append(row)
(new/'results.json').write_text(json.dumps(receipt,indent=2)+'\n');print('11/11 native results compared with pinned valid OCCT references; four exact tool hashes match')
