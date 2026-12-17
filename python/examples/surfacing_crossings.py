"""Crossing ribbon arrangements and a continuously certified curved panel."""
import argparse
import json
from pathlib import Path
from openkernel import Sheet, arrange_sheets
from surfacing_arrangements import round_trim
from surface_showcase import export


def ribbon(points, height=12, weights=None):
    return Sheet.bezier_surface([[(x,y,0),(x,y,height)] for x,y in points], weights)


def build():
    crossed = ribbon([(-20,0),(40,40),(-40,40),(20,0)],
                     weights=[[1,1],[1.1,1.1],[1.1,1.1],[1,1]])
    perforated = crossed.trim_wires([round_trim(.49),round_trim(.08,reverse=True)])
    first = ribbon([(-20,0),(10,20),(5,30),(0,30)])
    second = ribbon([(0,30),(-5,30),(-10,20),(20,0)])
    joined = arrange_sheets([first,second])
    rail = [(-20,8),(24,32),(24,-32),(-20,-8)]
    panel = Sheet.bezier_surface([
        [(x,y,0),(1.15*x,1.15*y,4),(1.2*x,1.2*y,12)] for x,y in rail])
    assert panel.certify_injective() == 'certified'
    assert crossed.certify_injective() == 'unresolved'
    return {'partitioned-ribbon':crossed.arrange_self_intersections(),
            'perforated-ribbon':perforated.arrange_self_intersections(),
            'tangent-seam-first':joined[0], 'tangent-seam-second':joined[1],
            'certified-curved-panel':panel}


if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    out=Path(parser.parse_args().out)
    shapes=build()
    export('crossings',shapes,out)
    (out/'proofs.json').write_text(json.dumps({
        'certified-curved-panel':shapes['certified-curved-panel'].certify_injective(),
        'crossing_arrangements':'retain crossings and every region; no clearance claim',
        'scope':'global interval proof on the whole support; numerical profile contact arrangement',
    },indent=2)+'\n')
