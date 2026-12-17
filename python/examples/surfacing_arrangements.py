"""Perforated mold surface partitioned by two inspection planes."""
import argparse
import json
from pathlib import Path
from openkernel import Sheet, Plane, arrange_sheets
from surface_showcase import export


def round_trim(radius, reverse=False):
    # Four cubic arcs define the design trim (not an exact rational circle).
    k = 0.5522847498307936
    segments = []
    for x, y in [(1, 0), (0, 1), (-1, 0), (0, -1)]:
        arc = [(x, y), (x-k*y, y+k*x), (-y+k*x, x+k*y), (-y, x)]
        segments.append([(0.5+radius*u, 0.5+radius*v) for u,v in arc])
    return [list(reversed(s)) for s in reversed(segments)] if reverse else segments


def build():
    z = [4, -4, 4]
    skin = Sheet.bezier_surface([
        [(-20+20*i, -20+20*j, z[i]+z[j]) for j in range(3)]
        for i in range(3)])
    skin = skin.trim_wires([round_trim(.46), round_trim(.1, reverse=True)])
    assert skin.certify_offset(.4) == 'certified'
    tools = [Sheet.plane((-22,22),(-22,22),Plane((0,0,h))) for h in [1,2]]
    split = arrange_sheets([skin, *tools])
    return {'perforated-dome':skin, 'partitioned-dome':split[0],
            'lower-inspection-plane':split[1], 'upper-inspection-plane':split[2],
            'mold-layer':split[0].thicken(.4)}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    out = Path(parser.parse_args().out)
    shapes = build()
    export('arrangements',shapes,out)
    (out/'local-offset-proof.json').write_text(json.dumps({
        'result':shapes['perforated-dome'].certify_offset(.4),
        'scope':'continuous ideal normal-map focal exclusion on the full support',
        'global_injectivity':False, 'fitted_offset_accuracy':False,
    },indent=2)+'\n')
