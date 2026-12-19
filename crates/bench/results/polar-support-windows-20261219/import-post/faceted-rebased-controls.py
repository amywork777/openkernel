import hashlib,itertools,json,random,re,subprocess,sys
from pathlib import Path
root=Path.cwd()
sys.path.insert(0,str(root/'import-corpus'))
from occt_probe import read_shape,measure
plan=json.loads((root/'.referee/takeover/combined/faceted-rebased-registration.json').read_text())
for f,h in plan['source'].items():
 assert hashlib.sha256((root/f).read_bytes()).hexdigest()==h,(f,'frozen source changed')
out=root/'.referee/takeover/combined/faceted-fresh';out.mkdir(exist_ok=True)
work=out/'work';(work/'.referee/takeover').mkdir(parents=True,exist_ok=True)
binary=root/'.referee/takeover/mesh-probe/target/release/import-mesh-probe'
rng=random.Random(plan['seed']);results=[]
for k in range(32):
 scale=10**rng.uniform(-3,1)
 a,b,c=[scale*rng.uniform(.5,2) for _ in range(3)]
 xy,xz,yz=[scale*rng.uniform(-.6,.6) for _ in range(3)]
 shift=[scale*rng.uniform(-3,3) for _ in range(3)]
 base=[(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)]
 points=[(shift[0]+a*x+xy*y+xz*z,shift[1]+b*y+yz*z,shift[2]+c*z) for x,y,z in base]
 triangles=[]
 for x,y,z in itertools.product(range(2),repeat=3):
  tri=[x,2+y,4+z]
  if (-1)**(x+y+z)<0:tri[1],tri[2]=tri[2],tri[1]
  if k%2:tri[1],tri[2]=tri[2],tri[1]
  triangles.append(tri)
 coords=','.join('('+','.join(repr(v) for v in p)+')' for p in points)
 faces=','.join('('+','.join(str(v+1) for v in tri)+')' for tri in triangles)
 text=f"""ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('fresh octahedron'),'2;1');
ENDSEC;
DATA;
#1=COORDINATES_LIST('',6,({coords}));
#2=TRIANGULATED_SURFACE_SET('',#1,6,(),(),({faces}));
#3=TESSELLATED_SHAPE_REPRESENTATION('',(#2),#4);
#4=(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#5)) REPRESENTATION_CONTEXT('',''));
#5=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.));
ENDSEC;
END-ISO-10303-21;
"""
 p=out/f'{k:02}.step';p.write_text(text)
 import os
 run=subprocess.run([str(binary),str(p)],cwd=work,env=dict(os.environ,FACETED_SOLID='1'),text=True,capture_output=True,timeout=30)
 (out/f'{k:02}.native.log').write_text(run.stderr)
 assert run.returncode==0,(k,run.stderr)
 native_volume=float(re.search(r' volume (\S+) area',run.stderr).group(1))
 exported=work/'.referee/takeover/ftc08-faceted.step'
 copy=out/f'{k:02}.faceted.step';copy.write_bytes(exported.read_bytes())
 s,_=read_shape(copy,{})
 m=measure(s);expected=4*a*b*c/3
 err=abs(m['volume']-expected)/expected
 native_err=abs(native_volume-expected)/expected
 assert m['valid'] and m['solids']==1 and m['faces']==8,(k,m)
 assert err<1e-10 and native_err<1e-10,(k,err,native_err)
 results.append(dict(case=k,expected_volume=expected,native_volume=native_volume,native_relative_error=native_err,occt=m,relative_error=err))
 (out/'results.json').write_text(json.dumps(results,indent=2))
print(json.dumps(dict(passed=len(results),maximum_relative_error=max(r['relative_error'] for r in results),maximum_native_relative_error=max(r['native_relative_error'] for r in results))))
