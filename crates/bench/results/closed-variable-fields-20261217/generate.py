"""Frozen smooth nonconstant normal fields on complete toroidal sheets."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Torus
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/closed-variable-fields")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args()
out=Path(args.output);out.mkdir(parents=True,exist_ok=True)
rows=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        for chart,(a,b) in enumerate([(.2,-.7),(-8.,-5.)]):
            u=(a,a+math.tau);v=(b,b+math.tau)
            for mode in ["u","v","both"]:
                key=f"{scale}-{int(reverse)}-{chart}-{mode}"
                source=Sheet.from_faces(Torus(3*scale,scale),[0])
                if reverse:source=source.reversed()
                source.export_step(out/f"{key}-source.step")
                source.export_xt(out/f"{key}-source.x_t")
                source=Sheet.read(out/f"{key}-source.step")
                nu=2 if mode=="v" else 5
                nv=2 if mode=="u" else 5
                sign=-1 if chart else 1
                base=.01*scale*sign;amp=.06*scale*sign
                values=[[base+amp*int((mode=="v" or i==2) and (mode=="u" or j==2))
                         for j in range(nv)]for i in range(nu)]
                row=dict(key=key,u=u,v=v,values=values,scale=scale,reverse=reverse,
                         source=f"{key}-source.step",mode=mode)
                try:
                    offset=source.variable_offset(values,u=u,v=v)
                    assert offset.is_valid and offset.counts==(1,0,0)
                    area=offset.area
                    assert area>0
                    offset.export_step(out/f"{key}-offset.step")
                    offset.export_xt(out/f"{key}-offset.x_t")
                    for ext in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-offset.{ext}")
                        assert readback.is_valid and readback.counts==(1,0,0)
                        assert abs(readback.area-area)/area<1e-7
                    row.update(accepted=True,offset=f"{key}-offset.step",native_area=area)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                rows.append(row)
assert len(rows)==24
(out/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated 24 closed variable-field offsets",sum(r["accepted"] for r in rows),"accepted")
