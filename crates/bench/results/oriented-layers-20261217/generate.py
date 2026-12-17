"""Generate original oriented-layer fixtures using the release Python wheel."""
import json
from pathlib import Path
from openkernel import Sheet, Cylinder

out=Path('.referee/oriented-layers');out.mkdir(parents=True,exist_ok=True)
solid=Cylinder(2,3)
# Select the cylindrical support rather than relying on face numbering.
candidates=[Sheet.from_faces(solid,[i]) for i in range(3)]
cylinder=next(s for s in candidates if abs(s.area-12*3.141592653589793)<1e-6).trim((.2,1.2),(.2,1.2))
shapes={'plane':Sheet.plane((0,1),(0,1)), 'cylinder':cylinder,
        'spline':Sheet.bezier_surface([[(i,j,.03*(i*i+j*j)) for j in range(3)] for i in range(3)])}
cases=[]
for name,base in shapes.items():
    for reverse in [False,True]:
        source=base.reversed() if reverse else base
        stem=f'{name}-{int(reverse)}';source.export_step(out/f'{stem}-source.step')
        # Exercise imported topology, not just native positive constructors.
        source=Sheet.read(out/f'{stem}-source.step')
        for distance in [-.03,.03]:
            offset=source.offset(distance);layer=source.thicken(distance)
            key=f'{stem}-{distance}'
            offset.export_step(out/f'{key}-offset.step');layer.export_step(out/f'{key}-layer.step')
            assert offset.is_valid and layer.is_valid and layer.volume>0
            cases.append(dict(key=key,source=f'{stem}-source.step',offset=f'{key}-offset.step',layer=f'{key}-layer.step',distance=distance,native_volume=layer.volume))
(out/'cases.json').write_text(json.dumps(cases,indent=2)+'\n')
print('Generated',len(cases),'offset/layer pairs')
