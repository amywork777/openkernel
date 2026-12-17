"""Native fit-window controls, imported before displacement."""
import json, math
from pathlib import Path
from openkernel import Cylinder, Cone, Torus, Sheet
out=Path('.referee/variable-windows');out.mkdir(parents=True,exist_ok=True)
rows=[]
partial=(.2,1.4);vertical=(.2,1.2);whole=(.2,.2+math.tau)
for kind,solid in [('cylinder',Cylinder(2,3)),('cone',Cone(2,1,3)),('torus',Torus(3,1))]:
    skin=next(s for s in [Sheet.from_faces(solid,[i]) for i in range(1 if kind=='torus' else 3)]
              if kind=='torus' or s.counts[1]==2)
    windows=[('partial',partial,vertical)]
    windows += [('whole-u',whole,vertical)]
    if kind=='torus': windows += [('whole-v',partial,whole)]
    for window,u,v in windows:
        for reverse in [False,True]:
            source=skin.trim(u,v)
            if reverse: source=source.reversed()
            key=f'{kind}-{window}-{int(reverse)}'
            source.export_step(out/f'{key}-source.step')
            source=Sheet.read(out/f'{key}-source.step')
            fields=[[[.03,.03],[.03,.03]]]
            if window=='partial':fields.append([[.01,.02],[.03,.04]])
            for index,values in enumerate(fields):
                offset=source.variable_offset(values,u=u,v=v)
                assert offset.is_valid
                name=f'{key}-{index}-offset.step';offset.export_step(out/name)
                rows.append(dict(key=f'{key}-{index}',source=f'{key}-source.step',
                                 offset=name,u=u,v=v,values=values))
(out/'cases.json').write_text(json.dumps(rows,indent=2)+'\n')
print('Generated',len(rows),'variable-window offset cases')
