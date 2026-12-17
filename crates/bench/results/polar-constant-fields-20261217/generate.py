"""Imported polar sphere fields, frozen inputs and analytic areas."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Sphere
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/polar-constant-fields")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args()
out=Path(args.output)
out.mkdir(parents=True,exist_ok=True)
rows=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        for operation in ["trim","extend"]:
            for i,(u,v) in enumerate([
                ((.3,1.4),(-math.pi/2,.4)),
                ((-8.,-5.9),(.2,math.pi/2)),
                ((1.1822563430549629,6.919696814669343),(-math.pi/2,math.pi/2)),
            ]):
                radius=2*scale
                original=Sheet.from_faces(Sphere(radius),[0])
                if reverse:original=original.reversed()
                sheet=getattr(original,operation)(u,v)
                distance=.05*scale*(-1 if operation=="extend" else 1)
                key=f"{scale}-{int(reverse)}-{operation}-{i}"
                source=f"{key}-source.step"
                sheet.export_step(out/source)
                sheet.export_xt(out/f"{key}-source.x_t")
                sheet=Sheet.read(out/source)
                r=radius+distance*(-1 if reverse else 1)
                factor=(u[1]-u[0])*(math.sin(v[1])-math.sin(v[0]))
                area=factor*r*r
                row=dict(key=key,distance=distance,u=u,v=v,source=source,
                         expected_source_area=factor*radius**2,expected_area=area)
                try:
                    offset=sheet.variable_offset([[distance]*2]*2,u=u,v=v)
                    assert offset.is_valid and offset.counts==sheet.counts
                    assert abs(offset.area-area)/area<1e-8
                    name=f"{key}-offset.step"
                    offset.export_step(out/name)
                    offset.export_xt(out/f"{key}-offset.x_t")
                    for suffix in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-offset.{suffix}")
                        assert readback.is_valid and readback.counts==offset.counts
                        assert abs(readback.area-area)/area<1e-8
                    row.update(accepted=True,offset=name,native_relative_area_error=abs(offset.area-area)/area)
                except Exception as e:
                    if not args.record_baseline:raise
                    row.update(accepted=False,error=str(e))
                rows.append(row)
assert len(rows)==24
(out/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated 24 polar constant-field offsets",sum(r["accepted"] for r in rows),"accepted")
