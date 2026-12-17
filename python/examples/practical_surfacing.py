"""Guide-shaped hood, twisted blade, tangent repair patch and curved G2 bridge."""
import argparse
from pathlib import Path
from openkernel import Sheet, Sphere, blend_sheets
from practical_surface_data import (hood_sections, hood_guides, support_points,
                                    NEIGHBORS, HOLE_MIDDLES, SWEEP_PROFILE, SWEEP_PATH)
from surface_showcase import export


def nearest_edge(sheet, point):
    return min(sheet.edges(3), key=lambda e: sum((a-b)**2 for a,b in zip(e['points'][1], point)))['index']


def guided_hood():
    return Sheet.loft(hood_sections(), parameters=[0,.5,1],
                      guides=hood_guides(), guide_parameters=[0,1])


def twisted_blade():
    return Sheet.sweep(SWEEP_PROFILE, SWEEP_PATH, twist=[0,90], scale=[1,.6], tolerance=1e-6)


def adjacent_faces():
    support = Sheet.bezier_surface(support_points())
    faces = [support.trim(u,v) for u,v in NEIGHBORS]
    edges = [nearest_edge(s, support.surface_point(u,v)) for s,(u,v) in zip(faces,HOLE_MIDDLES)]
    return list(zip(faces, edges))


def tangent_patch():
    return Sheet.fill_adjacent(adjacent_faces())


def curvature_bridge():
    support = Sheet.from_faces(Sphere(40), [0])
    first = support.trim((.2,1.2),(-.2,.1))
    second = support.trim((.2,1.2),(.4,.7))
    return blend_sheets(first, nearest_edge(first,support.surface_point(.7,.1)),
                        second,nearest_edge(second,support.surface_point(.7,.4)),
                        length=12,continuity=2)


def imported_repairs(directory):
    directory.mkdir(parents=True,exist_ok=True)
    path=directory/'trimmed-reversed-panel.step'
    Sheet.bezier_surface(support_points()).reversed().trim((.25,.75),(.25,.75)).export_step(path)
    imported=Sheet.read_faces(path,[0])
    return {'extended-imported-panel':imported.extend_g2((-.1,.9),(.1,1.15)),
            'untrimmed-imported-panel':imported.untrim()}


def build(directory):
    shapes={'guided-hood':guided_hood(),'twisted-blade':twisted_blade(),
            'tangent-repair-patch':tangent_patch(),'curvature-bridge':curvature_bridge()}
    shapes.update(imported_repairs(Path(directory)/'inputs'))
    return shapes


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',default='surface-output')
    directory=Path(parser.parse_args().out)
    export('practical',build(directory),directory)
