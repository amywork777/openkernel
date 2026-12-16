"""Exact rational bottle skin and open-ended wall study; closures are separate."""
from openkernel import Sheet
from surface_showcase import export
import argparse


def build():
    skin=Sheet.revolve([(22,0,0),(30,0,8),(32,0,50),(30,0,78),
                        (13,0,94),(9,0,111),(12,0,120)])
    return {'skin':skin,'wall':skin.thicken(-0.8)}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    export('bottle',build(),parser.parse_args().out)
