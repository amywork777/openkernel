"""Frozen follow-up normal offsets of complete nonconstant torus fits."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Torus
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/closed-fitted-offsets")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args();out=Path(args.output);out.mkdir(parents=True,exist_ok=True)
rows=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        for direction in [-1,1]:
            for mode in ["u","v","both"]:
                key=f"{scale}-{int(reverse)}-{direction}-{mode}"
                sheet=Sheet.from_faces(Torus(3*scale,scale),[0])
                if reverse:sheet=sheet.reversed()
                u=(-8.,-8.+math.tau);v=(.2,.2+math.tau)
                nu,nv=(2 if mode=="v" else 5),(2 if mode=="u" else 5)
                values=[[scale*(.01+.06*int((mode=="v" or i==2) and (mode=="u" or j==2)))
                         for j in range(nv)]for i in range(nu)]
                source=sheet.variable_offset(values,u=u,v=v)
                source.export_step(out/f"{key}-source.step")
                source.export_xt(out/f"{key}-source.x_t")
                source=Sheet.read(out/f"{key}-source.step")
                row=dict(key=key,scale=scale,reverse=reverse,distance=direction*.02*scale,
                         u=u,v=v,source=f"{key}-source.step")
                try:
                    offset=source.offset(row["distance"])
                    assert offset.is_valid and offset.counts==(1,0,0)
                    offset.export_step(out/f"{key}-offset.step")
                    offset.export_xt(out/f"{key}-offset.x_t")
                    for ext in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-offset.{ext}")
                        assert readback.is_valid and readback.counts==(1,0,0)
                        assert abs(readback.area-offset.area)/offset.area<1e-7
                    layer=source.thicken(row["distance"])
                    assert layer.is_valid and layer.volume>0
                    layer.export_step(out/f"{key}-layer.step")
                    layer.export_xt(out/f"{key}-layer.x_t")
                    row.update(accepted=True,offset=f"{key}-offset.step",native_area=offset.area,
                               layer=f"{key}-layer.step",native_volume=layer.volume)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                rows.append(row)
assert len(rows)==24
(out/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated24 closed fitted offsets",sum(r["accepted"] for r in rows),"accepted")
