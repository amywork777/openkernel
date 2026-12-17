"""Folded rational panels and a tangential contact skin, retaining every region."""
import argparse
from pathlib import Path
from openkernel import Sheet
from surfacing_arrangements import round_trim
from surface_showcase import export


def panel():
    points = []
    for i, (x, y) in enumerate([(-1, 0), (2, 2), (-2, 2), (1, 0)]):
        points.append([
            (30*(x+.15*i*j+(.04*i*(3-i) if j == 1 else 0)),
             30*(y*(1+.2*j)+(.07*x if j == 1 else 0)), 15*j)
            for j in range(3)])
    weights = [[1+.01*i+.02*j+.005*i*j for j in range(3)] for i in range(4)]
    return Sheet.bezier_surface(points, weights)


def build():
    folded = panel()
    perforated = folded.trim_wires([round_trim(.49), round_trim(.08, reverse=True)])
    rail = [(-.5, .25), (.75, -.75), (0, 19/12), (-.75, -.75), (.5, .25)]
    tangent = Sheet.bezier_surface([[(30*x, 30*y, 0), (30*x, 30*y, 30)] for x, y in rail])
    return {
        'folded-rational-panel': folded.arrange_self_intersections(),
        'perforated-folded-panel': perforated.arrange_self_intersections(),
        'tangential-contact-skin': tangent.arrange_self_intersections(),
    }


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', default='surface-output')
    export('atlas', build(), Path(parser.parse_args().out))
