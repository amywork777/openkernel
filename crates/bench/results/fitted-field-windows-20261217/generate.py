import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Cylinder
p=argparse.ArgumentParser();p.add_argument('--output',default='.referee/fitted-field-windows');p.add_argument('--record-baseline',action='store_true');args=p.parse_args()
out=Path(args.output);out.mkdir(parents=True,exist_ok=True)
rows=[]
for scale in [.01,1.]:
 for reverse in [False,True]:
  for kind in ['ruled','cylinder']:
   if kind=='ruled':
    a=[(0,0,0),(.2,0,.1),(.5,0,-.1),(.8,0,.2),(1,0,0)]
    b=[(x,1,z) for x,_,z in a]
    source=Sheet.ruled([tuple(x*scale for x in p) for p in a],[tuple(x*scale for x in p) for p in b],degree=3)
    u=(0.,1.);v=(0.,1.)
   else:
    solid=Cylinder(scale,3*scale)
    skin=next(s for s in [Sheet.from_faces(solid,[i]) for i in range(3)] if s.counts[1]==2)
    u=(0.,math.tau);v=(.2,.8)
    source=skin.trim(u,v).variable_offset([[.02*scale]*2]*2,u=u,v=v)
   if reverse:source=source.reversed()
   for index,(a,b) in enumerate([(.2,.8),(0.,.6),(.4,1.)]):
    uu=tuple(u[0]+(u[1]-u[0])*x for x in [a,b])
    vv=tuple(v[0]+(v[1]-v[0])*x for x in [a,b])
    trimmed=source.trim(uu,vv)
    key=f'{scale}-{int(reverse)}-{kind}-{index}'
    trimmed.export_step(out/f'{key}-source.step')
    trimmed=Sheet.read(out/f'{key}-source.step')
    row=dict(key=key,u=uu,v=vv,scale=scale,reverse=reverse,kind=kind,source=f"{key}-source.step",offset=f"{key}-offset.step")
    try:
     result=trimmed.variable_offset([[.01*scale,.02*scale],[.03*scale,.04*scale]],u=uu,v=vv)
     result.export_step(out/f'{key}-offset.step')
     result.export_xt(out/f'{key}-offset.x_t')
     for ext in ['step','x_t']:
      restored=Sheet.read(out/f'{key}-offset.{ext}')
      assert restored.is_valid and restored.counts==result.counts
      assert abs(restored.area-result.area)/result.area<1e-7
     row.update(accepted=True,area=result.area)
    except Exception as e:
     if not args.record_baseline:raise
     row.update(accepted=False,error=str(e))
    rows.append(row)
(out/'cases.json').write_text(json.dumps(rows,indent=2))
print('accepted',sum(x['accepted'] for x in rows),'/',len(rows))
print(rows[0])
