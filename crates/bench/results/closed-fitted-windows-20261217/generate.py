"""Frozen restoration of complete periodic fitted torus supports."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Torus
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/closed-fitted-windows")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args();out=Path(args.output);out.mkdir(parents=True,exist_ok=True)
rows=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        for operation in ["trim","extend","untrim"]:
            for mode in ["u","both"]:
                key=f"{scale}-{int(reverse)}-{operation}-{mode}"
                sheet=Sheet.from_faces(Torus(3*scale,scale),[0])
                if reverse:sheet=sheet.reversed()
                u=(-8.,-8.+math.tau);v=(.2,.2+math.tau)
                nu,nv=5,(2 if mode=="u" else 5)
                values=[[scale*(.01+.06*int(i==2 and (mode=="u" or j==2)))
                         for j in range(nv)]for i in range(nu)]
                source=sheet.variable_offset(values,u=u,v=v)
                source.export_step(out/f"{key}-source.step")
                source.export_xt(out/f"{key}-source.x_t")
                source=Sheet.read(out/f"{key}-source.step")
                row=dict(key=key,scale=scale,reverse=reverse,distance=.02*scale,
                         u=u,v=v,source=f"{key}-source.step",operation=operation)
                try:
                    if operation=="trim":
                        restored=source.trim(u,v)
                    else:
                        partial=source.trim((u[0]+.5,u[1]-.5),(v[0]+.4,v[1]-.4))
                        assert partial.is_valid and partial.area<source.area
                        partial.export_step(out/f"{key}-partial.step")
                        partial=Sheet.read(out/f"{key}-partial.step")
                        restored=partial.untrim() if operation=="untrim" else partial.extend(u,v)
                    assert restored.is_valid and restored.counts==(1,0,0)
                    assert abs(restored.area-source.area)/source.area<1e-7
                    restored.export_step(out/f"{key}-restored.step")
                    restored.export_xt(out/f"{key}-restored.x_t")
                    for ext in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-restored.{ext}")
                        assert readback.is_valid and readback.counts==(1,0,0)
                        assert abs(readback.area-source.area)/source.area<1e-7
                    offset=restored.offset(row["distance"])
                    assert offset.is_valid and offset.counts==(1,0,0)
                    offset.export_step(out/f"{key}-offset.step")
                    layer=restored.thicken(row["distance"])
                    assert layer.is_valid and layer.volume>0
                    layer.export_step(out/f"{key}-layer.step")
                    row.update(accepted=True,restored=f"{key}-restored.step",
                               native_restored_area=restored.area,
                               offset=f"{key}-offset.step",native_area=offset.area,
                               layer=f"{key}-layer.step",native_volume=layer.volume)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                rows.append(row)
assert len(rows)==24
(out/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated24 closed fitted support windows",sum(r["accepted"] for r in rows),"accepted")
