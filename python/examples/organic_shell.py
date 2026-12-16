"""Six-sided rational saddle shell built from homogeneous C2 boundary jets."""
from openkernel import Sheet
from surface_showcase import export
import argparse
import math


def build():
    polygon=[(.5+.44*math.cos(i*math.tau/6),.5+.44*math.sin(i*math.tau/6)) for i in range(6)]
    numerators=[];weights=[]
    point=lambda u,v:(120*(u-.5),100*(v-.5),140*(u-.5)**2-100*(v-.5)**2+20*u*v)
    for i,a in enumerate(polygon):
        b=polygon[(i+1)%len(polygon)];nx,ny=-(b[1]-a[1]),b[0]-a[0]
        p,q=point(*a),point(*b);mid=point((a[0]+b[0])/2,(a[1]+b[1])/2)
        positions=[p,tuple(2*m-(x+y)/2 for m,x,y in zip(mid,p,q)),q]
        tangents=[(120*nx,100*ny,(280*(u-.5)+20*v)*nx+(-200*(v-.5)+20*u)*ny) for u,v in [a,b]]
        curvature=[(0,0,280*nx*nx-200*ny*ny+40*nx*ny)]*2
        numerators.append((positions,tangents,curvature))
        weights.append(([1+.35*u+.2*v for u,v in [a,b]],[.35*nx+.2*ny]*2,[0.,0.]))
    skin=Sheet.rational_fill(polygon,numerators,weights)
    return {'skin':skin,'shell':skin.thicken(0.6)}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    export('organic-shell',build(),parser.parse_args().out)
