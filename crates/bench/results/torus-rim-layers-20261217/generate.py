"""Imported torus patches and one-period bands, with analytic layer volumes."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Torus
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/torus-rim-layers")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args()
out=Path(args.output)
out.mkdir(parents=True,exist_ok=True)
cases=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        source=Sheet.from_faces(Torus(3*scale,scale),[0])
        if reverse:source=source.reversed()
        stem=f"{scale}-{int(reverse)}"
        source.export_step(out/f"{stem}-original.step")
        source=Sheet.read(out/f"{stem}-original.step")
        for operation in ["trim","extend"]:
            for i,(u,v) in enumerate([
                ((.2,1.4),(.3,1.2)),
                ((-8.,-8.+math.tau),(-.7,.8)),
                ((.3,1.8),(-8.,-8.+math.tau)),
            ]):
                key=f"{stem}-{operation}-{i}"
                distance=.05*scale*(-1 if operation=="extend" else 1)
                radius=scale
                r=radius+distance*(-1 if reverse else 1)
                major=3*scale
                du=u[1]-u[0]
                dv=v[1]-v[0]
                ds=math.sin(v[1])-math.sin(v[0])
                source_area=du*radius*(major*dv+radius*ds)
                area=du*r*(major*dv+r*ds)
                volume=du*abs(major*dv*(r*r-radius*radius)/2+ds*(r**3-radius**3)/3)
                row=dict(key=key,distance=distance,u=u,v=v,expected_source_area=source_area,
                         expected_area=area,expected_volume=volume)
                try:
                    sheet=getattr(source,operation)(u,v)
                    assert sheet.is_valid
                    assert abs(sheet.area-source_area)/source_area<1e-8
                    sheet.export_step(out/f"{key}-source.step")
                    sheet.export_xt(out/f"{key}-source.x_t")
                    for ext in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-source.{ext}")
                        assert readback.is_valid
                        assert abs(readback.area-source_area)/source_area<1e-8
                    offset=sheet.offset(distance)
                    layer=sheet.thicken(distance)
                    assert offset.is_valid and layer.is_valid
                    offset.export_step(out/f"{key}-offset.step")
                    layer.export_step(out/f"{key}-layer.step")
                    row.update(source=f"{key}-source.step",offset=f"{key}-offset.step",layer=f"{key}-layer.step")
                    assert abs(offset.area-area)/area<1e-8
                    error=abs(layer.volume-volume)/volume
                    row.update(accepted=True,native_relative_volume_error=error,native_budget_pass=error<1e-7)
                    if not args.record_baseline:assert error<1e-7,(key,error)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                cases.append(row)
assert len(cases)==24
(out/"cases.json").write_text(json.dumps(cases,indent=2)+"\n")
print("Generated 24 torus rim-layer windows",sum(r["accepted"] for r in cases),"accepted")
