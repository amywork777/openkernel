import random,secrets,json,math,hashlib
from pathlib import Path
seed=4382475680955221230;rng=random.Random(seed)
def norm(v):
 m=math.sqrt(sum(x*x for x in v));return [x/m for x in v]
def cross(a,b):return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def make(count,split):
 cases=[]
 for j in range(count):
  n=4+j%3;group=['spheres','cylinders','mixed','cones'][(j//3)%4];scale=10**rng.uniform(-1.1,1.1);origin=[rng.uniform(-14,14)*scale for _ in range(3)];axis=norm([rng.uniform(-1,1) for _ in range(3)])
  rotation=rng.uniform(0,math.tau);supports=[]
  for i in range(n):
   az=rotation+math.tau*(i+rng.uniform(-.12,.12))/n;polar=rng.uniform(.85,1.1);normal=[math.sin(polar)*math.cos(az),math.sin(polar)*math.sin(az),math.cos(polar)]
   t=norm(cross(normal,[0,0,1]));u=cross(normal,t);turn=rng.uniform(0,math.tau);t=[math.cos(turn)*x+math.sin(turn)*y for x,y in zip(t,u)]
   kind={'spheres':0,'cylinders':1,'mixed':i%3,'cones':2}[group];supports.append(dict(kind=kind,normal=normal,tangent=t,radius=rng.uniform(7,14)*scale,slope=rng.uniform(.05,.14)))
  cases.append(dict(id=f'{split}-{j:02d}',group=group,n=n,scale=scale,origin=origin,axis=axis,mode=(j//12)%2,radius=rng.uniform(.045,.16)*scale,supports=supports))
 return cases

plan=dict(seed=seed,baseline="5522dc2991b3a100311be92a1f9ecb18b55e414a",policy="Frozen before evaluation. No retuning after opening confirmation. Count every attempt and source failure, no replacement. Report mixed-convexity and convex controls separately.",timeout_seconds=90)
plan["mixed"]=make(24,"seam-regression-confirmation")
for c in plan["mixed"]:c["mode"]=1
plan["convex"]=make(12,"seam-regression-convex")
for c in plan["convex"]:c["mode"]=0
p=Path(__file__).with_name("plan.json");data=json.dumps(plan,indent=2)+"\n"
if p.exists():assert p.read_text()==data,"Frozen plan must not change"
else:p.write_text(data)
print(hashlib.sha256(data.encode()).hexdigest())
