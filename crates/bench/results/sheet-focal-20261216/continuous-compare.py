from pathlib import Path
import subprocess,json,hashlib
out=Path('.referee/continuous-surfaces');report={'revision':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'native':[],'occt':json.loads((out/'occt-validation.json').read_text())}
values={}
for path in sorted(out.rglob('*')):
 if path.suffix not in ['.step','.x_t']:continue
 p=subprocess.run(['target/release/examples/referee','read-step' if path.suffix=='.step' else 'read'],input=path.read_text(),text=True,capture_output=True,check=True,timeout=30)
 data=json.loads(p.stdout);step=path.suffix=='.step'
 row={'file':path.name,'sha256':hashlib.sha256(path.read_bytes()).hexdigest(),'counts':data[:3],'volume_mm3':data[3]*(1e9 if step else 1),'area_mm2':data[4]*(1e6 if step else 1)}
 values[path.name]=row;report['native'].append(row)
for row in report['occt']['shapes']:
 a=values[row['file']];b=values[Path(row['file']).with_suffix('.x_t').name]
 assert a['counts']==b['counts'],(a,b)
 for prop in ['area_mm2','volume_mm3']:
  assert abs(a[prop]-b[prop])<1e-7*max(1,abs(b[prop])),(a,b,prop)
  error=abs(a[prop]-row[prop])/max(1,abs(row[prop]));row[prop+'_relative_error']=error
  assert error<1e-6,(row,prop)
(out/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps({'native_exports':len(values),'occt_shapes':len(report['occt']['shapes']),'max_normalized_area_error':max(r['area_mm2_relative_error'] for r in report['occt']['shapes']),'max_normalized_volume_error':max(r['volume_mm3_relative_error'] for r in report['occt']['shapes'])},indent=2))
