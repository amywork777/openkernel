"""Independent wide-lune regression checks with analytic volume expectations."""
import argparse,json
from pathlib import Path
from OCP.STEPControl import STEPControl_Reader
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.IFSelect import IFSelect_RetDone
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
p=argparse.ArgumentParser()
p.add_argument("--output",default=".referee/sphere-pole-layers-holdout")
args=p.parse_args()
root=Path(args.output)
rows=json.loads((root/"cases.json").read_text())
assert len(rows)==64
report=[]
for row in rows:
    reader=STEPControl_Reader()
    assert reader.ReadFile(str(root/f"{row['index']}.step"))==IFSelect_RetDone
    assert reader.TransferRoots()>0
    shape=reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(),row
    explorer=TopExp_Explorer(shape,TopAbs_SOLID)
    count=0
    while explorer.More(): count+=1;explorer.Next()
    assert count==1,row
    props=GProp_GProps()
    BRepGProp.VolumeProperties_s(shape,props,1e-10,False,False)
    volume=props.Mass()
    error=abs(volume-row["expected_volume"])/row["expected_volume"]
    assert volume>0 and error<1e-7,(row,error)
    report.append(dict(index=row["index"],valid=True,solid_count=1,volume=volume,relative_volume_error=error))
(root/"referee.json").write_text(json.dumps(report,indent=2)+"\n")
print("OCCT passed 64 frozen randomized pole-layer controls")
