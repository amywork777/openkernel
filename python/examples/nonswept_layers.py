"""Intersecting tensor-spline layers and exactly certified distinct-support skins."""
import argparse
import json
from pathlib import Path
from openkernel import Sheet, sew_sheets
from surface_showcase import export


def build():
    # The mixed quadratic term makes this a tensor surface, not a translated rail.
    skin = Sheet.bezier_surface([[(i,j,.02*i*i*j*j) for j in range(3)] for i in range(3)])
    a = skin.thicken(.3)
    b = a.moved((.6,.5,.02))
    joined, common, cut = a+b, a&b, a-b
    assert abs(a.volume+b.volume-joined.volume-common.volume)<1e-6
    assert abs(a.volume-cut.volume-common.volume)<1e-6
    def panel(left):
        return Sheet.bezier_surface([
            [(x,j,.02*(x*x+j*j)+.003*x*j*j) for j in range(4)]
            for x in (range(-3,1) if left else range(4))])
    panels=sew_sheets([panel(True),panel(False)])
    assert panels.certify_injective() == 'certified'
    return {'first-layer':a,'second-layer':b,'union':joined,
            'intersection':common,'difference':cut,'certified-skins':panels}


if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    out=Path(parser.parse_args().out)
    shapes=build()
    export('nonswept',shapes,out)
    # Regression for the original imported-sheet -> tolerant -> XT failure.
    restored=Sheet.read(out/'nonswept-certified-skins.step').with_tolerance(1e-5)
    restored.export_xt(out/'nonswept-tolerant-skins.x_t')
    assert Sheet.read(out/'nonswept-tolerant-skins.x_t').is_valid
    (out/'certificate.json').write_text(json.dumps({
        'distinct-support-skins':shapes['certified-skins'].certify_injective(),
        'tolerant-xt-readback':'valid',
    },indent=2)+'\n')
