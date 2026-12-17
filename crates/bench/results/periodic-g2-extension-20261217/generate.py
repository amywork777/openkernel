"""G2 continuation along the open direction of imported periodic splines."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Cylinder,Torus
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/periodic-g2-extension")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args();out=Path(args.output);out.mkdir(parents=True,exist_ok=True)
rows=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        for side in ["low","high","both"]:
            for periodic in ["u","v"]:
                key=f"{scale}-{int(reverse)}-{side}-{periodic}"
                if periodic=="u":
                    solid=Cylinder(scale,3*scale)
                    skin=next(s for s in [Sheet.from_faces(solid,[i]) for i in range(3)] if s.counts[1]==2)
                    u=(-.3,-.3+math.tau);v=(.2,.8)
                else:
                    skin=Sheet.from_faces(Torus(3*scale,scale),[0])
                    u=(.2,1.2);v=(-.3,-.3+math.tau)
                source=skin.trim(u,v).variable_offset([[.02*scale]*2]*2,u=u,v=v)
                if reverse:source=source.reversed()
                source.export_step(out/f"{key}-source.step")
                source.export_xt(out/f"{key}-source.x_t")
                source=Sheet.read(out/f"{key}-source.step")
                grow=lambda w:(w[0]-(.05 if side!="high" else 0),w[1]+(.05 if side!="low" else 0))
                target_u=u if periodic=="u" else grow(u)
                target_v=grow(v) if periodic=="u" else v
                row=dict(key=key,scale=scale,reverse=reverse,periodic=periodic,
                         u=u,v=v,target_u=target_u,target_v=target_v,source=f"{key}-source.step")
                try:
                    result=source.extend_g2(target_u,target_v)
                    assert result.is_valid and result.counts==(1,2,0)
                    result.export_step(out/f"{key}-extended.step")
                    result.export_xt(out/f"{key}-extended.x_t")
                    for ext in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-extended.{ext}")
                        assert readback.is_valid and readback.counts==result.counts
                        assert abs(readback.area-result.area)/result.area<1e-7
                    row.update(accepted=True,extended=f"{key}-extended.step",native_area=result.area)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                rows.append(row)
assert len(rows)==24
(out/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated",len(rows),"periodic G2 extensions",sum(x["accepted"] for x in rows),"accepted")
