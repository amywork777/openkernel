"""Sheet joins: disappearing bevels, tolerant caps, rolling fillets and G2 bridges."""
import argparse
import json
from pathlib import Path
from openkernel import Box, Cylinder, Plane, Polygon, Sheet, blend_sheets, extrude, fillet_sheets
from surface_showcase import export


def build():
    prism=extrude(Polygon((0,0),(30,0),(30,20),(2,20),(0,18)),amount=10)
    sides=[face.index for face in prism.faces() if abs(face.direction[2])<.5]
    skin=Sheet.from_faces(prism,sides)
    tolerant=Sheet.from_faces(Box(20,20,20),[0,2]).with_tolerance(1e-5)
    first=Sheet.plane((-20,0),(0,30))
    second=Sheet.plane((5,25),(-20,0),Plane.YZ)
    a=Sheet.bezier_surface([[(10*i,-20+10*j/3,.5*(i*i+j*j)) for j in range(4)] for i in range(4)])
    b=Sheet.bezier_surface([[(10*i,10+10*j/3,8+.5*(i*i+j*j)) for j in range(4)] for i in range(4)])
    return {
        'bevel-miter':skin.thicken(-4,check_chord=.08),
        'filled-cell':skin.thicken(-11,check_chord=.08),
        'tolerant-miter':tolerant.thicken(1),
        'planar-fillet':fillet_sheets(first,second,2),
        'curved-fillet':Sheet.from_faces(Cylinder(20,30),[1,2]).fillet(0,2),
        'g2-bridge':blend_sheets(a,2,b,0,length=20,continuity=2),
    }


def crossing_control():
    ribbon=Sheet.bezier_surface([[(x,y,0),(x,y,.3)] for x,y in [(-1,0),(2,2),(-2,2),(1,0)]])
    report=ribbon.self_intersections(.002)
    assert report['intersections']
    return report


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    directory=Path(parser.parse_args().out)
    export('sheet-joining',build(),directory)
    (directory/'crossing-control.json').write_text(json.dumps(crossing_control(),indent=2)+'\n')
