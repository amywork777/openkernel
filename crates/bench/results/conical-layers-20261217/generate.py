"""Original analytic cone controls; no external geometry construction."""
import json, math
from pathlib import Path
from openkernel import Sheet, Cone
out=Path('.referee/conical-layers');out.mkdir(parents=True,exist_ok=True)
solid=Cone(2,1,3)
cone=next(s for s in [Sheet.from_faces(solid,[i]) for i in range(3)] if s.counts[1]==2)
cases=[]
for name,u,v,distances in [
    ('partial',(.2,1.4),(-1.5,-.2),[-.05,.05]),
    ('periodic',(.2,.2+2*math.pi),(-1.5,-.2),[-.05,.05]),
    ('reanchored',(.2,1.4),(3,5),[-2.5]),
    ('hole',(.2,1.4),(3,5),[-2.5])]:
    base=cone.trim(u,v)
    if name=='hole':
        base=base.trim_polygon([(.2,3),(1.4,3),(1.4,5),(.2,5)],
                              [[(.5,3.5),(.5,4.5),(1.,4.5),(1.,3.5)]])
    for reverse in [False,True]:
        source=base.reversed() if reverse else base
        stem=f'{name}-{int(reverse)}';source.export_step(out/f'{stem}-source.step')
        source=Sheet.read(out/f'{stem}-source.step')
        for natural in distances:
            distance=natural*(-1 if reverse else 1)
            offset=source.offset(distance);layer=source.thicken(distance)
            key=f'{stem}-{distance}'
            assert offset.is_valid and layer.is_valid and layer.volume>0
            offset.export_step(out/f'{key}-offset.step');layer.export_step(out/f'{key}-layer.step')
            cases.append(dict(key=key,source=f'{stem}-source.step',offset=f'{key}-offset.step',
                              layer=f'{key}-layer.step',distance=distance,native_volume=layer.volume,u=u,v=v))
(out/'cases.json').write_text(json.dumps(cases,indent=2)+'\n')
print('Generated',len(cases),'conical offset/layer pairs')
