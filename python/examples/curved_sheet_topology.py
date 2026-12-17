"""Rounded wall skin: one cavity splits into two and then closes completely."""
import argparse
from pathlib import Path
from openkernel import Axis, Polygon, Sheet, extrude, fillet
from surface_showcase import export


def build():
    outline=[(0,0),(20,0),(20,7.5),(40,7.5),(40,0),(60,0),
             (60,30),(40,30),(40,22.5),(20,22.5),(20,30),(0,30)]
    blank=extrude(Polygon(*outline),amount=20)
    rounded=fillet(blank.edges().filter_by(Axis.Z),1.25)
    walls=[f.index for f in rounded.faces() if abs(f.direction[2])<.5]
    skin=Sheet.from_faces(rounded,walls)
    filled=skin.thicken(-20)
    assert abs(filled.volume-rounded.volume)<1e-6
    return {'rounded-skin':skin,'thin-layer':skin.thicken(-1),
            'split-cavity':skin.thicken(-8),'filled-cell':filled}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    export('curved-topology',build(),Path(parser.parse_args().out))
