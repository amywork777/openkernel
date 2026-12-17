"""Frozen exact-pole partial-longitude sphere layer fixtures."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Sphere
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/sphere-pole-layers")
p.add_argument("--record-baseline",action="store_true")
args=p.parse_args()
out=Path(args.output)
out.mkdir(parents=True,exist_ok=True)
cases=[]
for scale in [.01,1.]:
    for reverse in [False,True]:
        source=Sheet.from_faces(Sphere(2*scale),[0])
        if reverse: source=source.reversed()
        stem=f"{scale}-{int(reverse)}"
        source.export_step(out/f"{stem}-original.step")
        source=Sheet.read(out/f"{stem}-original.step")
        for operation,u0,span in [("trim",.3,1.1),("extend",-8.,2.1)]:
            for i,v in enumerate([(-math.pi/2,.4),(.2,math.pi/2),(-math.pi/2,math.pi/2)]):
                key=f"{stem}-{operation}-{i}"
                radius=2*scale
                distance=.05*scale*(-1 if operation=="extend" else 1)
                r=radius+distance*(-1 if reverse else 1)
                factor=span*(math.sin(v[1])-math.sin(v[0]))
                row=dict(key=key,distance=distance,expected_source_area=factor*radius**2,
                         expected_area=factor*r*r,expected_volume=factor*abs(r**3-radius**3)/3)
                try:
                    sheet=getattr(source,operation)((u0,u0+span),v)
                    assert sheet.is_valid
                    assert abs(sheet.area-row["expected_source_area"])/row["expected_source_area"]<1e-8
                    sheet.export_step(out/f"{key}-source.step")
                    sheet.export_xt(out/f"{key}-source.x_t")
                    for ext in ["step","x_t"]:
                        readback=Sheet.read(out/f"{key}-source.{ext}")
                        assert readback.is_valid
                        assert abs(readback.area-sheet.area)/sheet.area<1e-8
                    offset=sheet.offset(distance)
                    layer=sheet.thicken(distance)
                    assert offset.is_valid and layer.is_valid
                    offset.export_step(out/f"{key}-offset.step")
                    layer.export_step(out/f"{key}-layer.step")
                    row.update(source=f"{key}-source.step",offset=f"{key}-offset.step",layer=f"{key}-layer.step")
                    error=abs(layer.volume-row["expected_volume"])/row["expected_volume"]
                    assert error<1e-7,(key,error)
                    row.update(accepted=True,native_relative_volume_error=error)
                except Exception as exc:
                    if not args.record_baseline: raise
                    row.update(accepted=False,error=f"{type(exc).__name__}: {exc}")
                cases.append(row)
assert len(cases)==24
(out/"cases.json").write_text(json.dumps(cases,indent=2)+"\n")
print("Generated 24 spherical pole-layer windows",sum(c["accepted"] for c in cases),"accepted")
