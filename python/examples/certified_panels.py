"""Three-panel fender and a nonconvex inward miter with a closing neck."""
import argparse
import json
from pathlib import Path
from openkernel import Polygon, Sheet, extrude, sew_sheets
from certified_fender import build as fender
from surface_showcase import export


def build():
    skin = fender()['fender-skin']
    cuts = [0, .25, .75, 1]
    panels = [skin.trim((a, b), (0, 1)) for a, b in zip(cuts, cuts[1:])]
    assembled = sew_sheets(panels)
    assert assembled.certify_injective() == 'certified'
    # A 60 x 30 mm profile, two broad ends and a 15 mm central neck.
    outline = [(0,0),(20,0),(20,7.5),(40,7.5),(40,0),(60,0),
               (60,30),(40,30),(40,22.5),(20,22.5),(20,30),(0,30)]
    blank = extrude(Polygon(*outline), amount=20)
    sides = [f.index for f in blank.faces() if abs(f.direction[2]) < .5]
    layer = Sheet.from_faces(blank, sides).thicken(-8)
    assert abs(layer.volume - 27760) < 1e-5
    return {'fender-panels': assembled, 'closed-neck': layer}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', default='surface-output')
    out = Path(parser.parse_args().out)
    shapes = build()
    export('certified-panels', shapes, out)
    step=Sheet.read(out/'certified-panels-fender-panels.step')
    xt=Sheet.read(out/'certified-panels-fender-panels.x_t')
    assert step.certify_injective() == xt.certify_injective() == 'certified'
    (out / 'certificate.json').write_text(json.dumps({
        'step-readback': step.certify_injective(),
        'xt-readback': xt.certify_injective(),
        'fender-panels': shapes['fender-panels'].certify_injective(),
        'closed-neck-volume-mm3': shapes['closed-neck'].volume,
    }, indent=2) + '\n')
