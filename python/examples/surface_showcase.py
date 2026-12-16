"""Shared export and dependency-free shaded SVG preview for the surface studies."""
from pathlib import Path
import json
import math


def export(name, shapes, directory):
    directory=Path(directory);directory.mkdir(parents=True,exist_ok=True)
    report={}
    for label,shape in shapes.items():
        valid=shape.is_valid() if callable(shape.is_valid) else shape.is_valid
        if not valid:
            raise ValueError(f"{label}: invalid model")
        stem=directory/f"{name}-{label}"
        shape.export_step(stem.with_suffix('.step'))
        shape.export_xt(stem.with_suffix('.x_t'))
        vertices,faces=shape.tessellate(0.08,8)
        preview(vertices,faces,stem.with_suffix('.svg'),f"{name} · {label}")
        report[label]={'valid':valid,'vertices':len(vertices),'triangles':len(faces)}
        if hasattr(shape,'volume'):
            report[label]['volume']=shape.volume
    (directory/f'{name}.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))


def preview(vertices, faces, path, title):
    # Fixed orthographic camera; painter sorting is only for the illustration.
    projected=[(0.82*x+0.57*y,0.30*x-0.43*y-0.85*z,0.48*x-0.70*y+0.53*z) for x,y,z in vertices]
    xs,ys,_=zip(*projected)
    scale=min(850/max(max(xs)-min(xs),1e-9),730/max(max(ys)-min(ys),1e-9))
    cx,cy=(max(xs)+min(xs))/2,(max(ys)+min(ys))/2
    items=['<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1000" viewBox="0 0 1000 1000">',
           '<rect width="1000" height="1000" fill="#101c2c"/>',
           f'<text x="50" y="55" fill="#e9f1fc" font-family="sans-serif" font-size="26">{title}</text>']
    for tri in sorted(faces,key=lambda f:sum(projected[i][2] for i in f)):
        a,b,c=[vertices[i] for i in tri]
        u=[b[i]-a[i] for i in range(3)];v=[c[i]-a[i] for i in range(3)]
        n=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]]
        length=math.sqrt(sum(x*x for x in n)) or 1
        light=0.45+0.5*abs(sum(x*y for x,y in zip(n,(-0.3,-0.4,0.866)))/length)
        color=f'rgb({int(63*light)},{int(188*light)},{int(231*light)})'
        points=' '.join(f'{500+(projected[i][0]-cx)*scale:.2f},{515+(projected[i][1]-cy)*scale:.2f}' for i in tri)
        items.append(f'<polygon points="{points}" fill="{color}" stroke="{color}" stroke-width="0.3"/>')
    items.append('<text x="50" y="950" fill="#8098b8" font-family="sans-serif" font-size="15">OpenKernel · original surface study · numeric coordinates in mm</text></svg>')
    path.write_text('\n'.join(items))
