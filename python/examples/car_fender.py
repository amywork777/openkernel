"""Trimmed, crowned fender with a curved wheel opening and a finite wall."""
from openkernel import Sheet
from surface_showcase import export
import argparse


def build():
    net=[[(x,y,z+cross) for y,cross in [(-48,0),(-16,24),(16,28),(48,4)]]
         for x,z in [(-120,4),(-40,24),(40,26),(120,0)]]
    support=Sheet.bezier_surface(net)
    boundary=[[(0,0),(.2,0)],[(.2,0),(.24,.5),(.76,.5),(.8,0)],
              [(.8,0),(1,0)],[(1,0),(1,1)],[(1,1),(0,1)],[(0,1),(0,0)]]
    skin=support.trim_wires([boundary])
    return {'skin':skin,'panel':skin.thicken(0.8)}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    export('car-fender',build(),parser.parse_args().out)
