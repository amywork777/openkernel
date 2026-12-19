from pathlib import Path
import subprocess,json,os,hashlib,traceback
root=Path.cwd(); out=root/'.referee/takeover/combined'; base=root/'.referee/takeover'
py='/Users/amyzhou/Desktop/Code/openkernel/.referee/venv/bin/python'
steps=[]
def run(name,args,**kw):
 (out/'post-status.json').write_text(json.dumps(dict(state='running',step=name,completed=steps)))
 with (out/(name+'.log')).open('w') as f:
  subprocess.run(args,stdout=f,stderr=subprocess.STDOUT,check=True,**kw)
 steps.append(name)
try:
 assert json.loads((out/'status.json').read_text())['state']=='passed'
 assert len(json.loads((out/'status.json').read_text())['completed'])==31
 assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()=='0de850a20c834b18ed50cd1778708926ebe58095'
 assert not subprocess.check_output(['git','status','--porcelain'],text=True).strip()
 assert subprocess.check_output(['git','ls-remote','origin','refs/heads/main'],text=True).split()[0]=='b279a0df4cb0dff955afda1383735213414caad2'
 run('rebuild-import',['python3',str(base/'cargo.py'),'build','--release','--locked','-p','openkernel-step','--example','import_corpus'])
 run('rebuild-mesh',['python3',str(base/'cargo.py'),'build','--release','--locked','--manifest-path',str(base/'mesh-probe/Cargo.toml')])
 run('replay-512',['python3',str(base/'replay.py'),'target/release/examples/import_corpus','import-corpus/manifest.json',str(out/'candidate-512.json')])
 s=(base/'audit-paired.py').read_text().replace("out = Path('crates/bench/results/import-facets-20261219')","out = Path('.referee/takeover/combined')").replace("path = root / f'{label}-512.json'","path = (out if label == 'candidate' else root) / f'{label}-512.json'")
 (out/'audit-paired.py').write_text(s)
 run('paired-audit',['python3',str(out/'audit-paired.py')])
 work=out/'ftc08-work'; (work/'.referee/takeover').mkdir(parents=True,exist_ok=True)
 run('ftc08-probe',[str(base/'mesh-probe/target/release/import-mesh-probe'),str(base/'cache/nist-extra-nist_ftc_08_asme1_ap242-e4-tg.step')],cwd=work,env=dict(os.environ,FACETED_SOLID='1'))
 s=(base/'faceted-referee.py').read_text().replace('p=Path(".referee/takeover/ftc08-faceted.step")','p=Path(".referee/takeover/combined/ftc08-work/.referee/takeover/ftc08-faceted.step")')
 (out/'faceted-referee.py').write_text(s)
 run('ftc08-ocp',[py,str(out/'faceted-referee.py')])
 s=(base/'faceted-fresh.py').read_text().replace("out=root/'.referee/takeover/faceted-fresh'","out=root/'.referee/takeover/combined/faceted-fresh'")
 (out/'faceted-fresh.py').write_text(s)
 run('registered32',[py,str(out/'faceted-fresh.py')])
 artifacts=['target/release/examples/import_corpus','.referee/takeover/mesh-probe/target/release/import-mesh-probe']
 (out/'rebuilt-artifacts.json').write_text(json.dumps({p:hashlib.sha256((root/p).read_bytes()).hexdigest() for p in artifacts},indent=2))
 (out/'post-status.json').write_text(json.dumps(dict(state='passed',completed=steps,source=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip())))
except BaseException as e:
 (out/'post-status.json').write_text(json.dumps(dict(state='failed',error=str(e),completed=steps)))
 raise
