"""Radial offset envelopes before and after cavity collapse / hole closure."""
import argparse
from pathlib import Path
from openkernel import Sheet, Sphere, Torus
from surface_showcase import export


def build():
    sphere = Sheet.from_faces(Sphere(12), [0])
    torus = Sheet.from_faces(Torus(18, 6), [0])
    return {
        'sphere-skin': sphere,
        'sphere-layer': sphere.thicken(-3),
        'sphere-filled': sphere.thicken(-15),
        'torus-skin': torus,
        'torus-open-hole': torus.thicken(9),
        'torus-closed-hole': torus.thicken(15),
        'torus-filled-tube': torus.thicken(-8),
    }


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', default='surface-output')
    export('envelopes', build(), Path(parser.parse_args().out))
