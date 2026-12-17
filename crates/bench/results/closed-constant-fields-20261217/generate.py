"""Constant scalar fields over complete analytic supports, with analytic areas."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Sphere,Torus
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/closed-constant-fields")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args()
out=Path(args.output)
out.mkdir(parents=True,exist_ok=True)
rows=[]
for kind in ["sphere","torus"]:
    for scale in [.01,1.]:
        radius=(2 if kind=="sphere" else 1)*scale
        solid=Sphere(radius) if kind=="sphere" else Torus(3*scale,radius)
        for reverse in [False,True]:
            sheet=Sheet.from_faces(solid,[0])
            if reverse:sheet=sheet.reversed()
            for d in [-.05,0.,.05]:
                distance=d*scale
                key=f"{kind}-{scale}-{int(reverse)}-{d}"
                source=f"{key}-source.step"
                sheet.export_step(out/source)
                sheet.export_xt(out/f"{key}-source.x_t")
                original=Sheet.read(out/source)
                u=(-8.,-8.+math.tau)
                v=(-math.pi/2,math.pi/2) if kind=="sphere" else (.3,.3+math.tau)
                r=radius+distance*(-1 if reverse else 1)
                area=4*math.pi*r*r if kind=="sphere" else 4*math.pi**2*3*scale*r
                source_area=4*math.pi*radius**2 if kind=="sphere" else 4*math.pi**2*3*scale*radius
                row=dict(key=key,kind=kind,distance=distance,u=u,v=v,source=source,
                         expected_source_area=source_area,expected_area=area)
                try:
                    offset=original.variable_offset([[distance]*2]*2,u=u,v=v)
                    assert offset.is_valid and offset.counts==(1,0,0)
                    assert abs(offset.area-area)/area<1e-8
                    name=f"{key}-offset.step"
                    offset.export_step(out/name)
                    offset.export_xt(out/f"{key}-offset.x_t")
                    for suffix in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-offset.{suffix}")
                        assert readback.is_valid and readback.counts==(1,0,0)
                        assert abs(readback.area-area)/area<1e-8
                    row.update(accepted=True,offset=name,native_relative_area_error=abs(offset.area-area)/area)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                rows.append(row)
assert len(rows)==24
(out/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated 24 closed constant-field offsets",sum(r["accepted"] for r in rows),"accepted")
