"""Reproduce the frozen randomized diagnostic family after fixing wide lunes."""
import argparse,json,math
from pathlib import Path
from openkernel import Sheet,Sphere
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/sphere-pole-layers-holdout")
args=p.parse_args()
root=Path(args.output)
root.mkdir(parents=True,exist_ok=True)
inputs=json.loads(Path(__file__).with_name("holdout-inputs.json").read_text())
rows=[]
assert len(inputs)==64
for row in inputs:
    row=dict(row)
    radius=2*row["scale"]
    source=Sheet.from_faces(Sphere(radius),[0])
    if row["reverse"]: source=source.reversed()
    sheet=source.trim((row["u0"],row["u0"]+row["span"]),tuple(row["v"]))
    layer=sheet.thicken(row["distance"])
    r=radius+row["distance"]*(-1 if row["reverse"] else 1)
    volume=row["span"]*(math.sin(row["v"][1])-math.sin(row["v"][0]))*abs(r**3-radius**3)/3
    error=abs(layer.volume-volume)/volume
    assert layer.is_valid and error<1e-7,(row,error)
    layer.export_step(root/f"{row['index']}.step")
    row.update(expected_volume=volume,native_relative_volume_error=error)
    rows.append(row)
(root/"cases.json").write_text(json.dumps(rows,indent=2)+"\n")
print("Generated 64 frozen randomized pole-layer controls")
