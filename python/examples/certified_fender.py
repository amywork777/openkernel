"""An original wheel-arch fender skin with a continuous injectivity certificate.

The certificate covers the entire freeform support, including between samples.
It does not certify offset injectivity or the final manufactured assembly.
"""
import argparse
import json
from pathlib import Path
from openkernel import Sheet
from surface_showcase import export


def build():
    # Longitudinal crown, wheel-arch shoulder and sloped hood attachment.
    crown = [0, 45, 100, 80, 20]
    shoulder = [0, 12, 90, 120, 35]
    points = [[(i * 300, j * 150,
                crown[i] + shoulder[j] + (i - 2) * (j - 2) * 4)
               for j in range(5)] for i in range(5)]
    skin = Sheet.bezier_surface(points)
    assert skin.certify_injective() == 'certified'
    return {'fender-skin': skin}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', default='surface-output')
    out = Path(parser.parse_args().out)
    shapes = build()
    export('certified', shapes, out)
    (out / 'certificate.json').write_text(json.dumps({
        name: shape.certify_injective() for name, shape in shapes.items()
    }, indent=2) + '\n')
