"""Independently bound source trim displacement with public OCP measurements."""
import json
from pathlib import Path
import sys

import numpy as np
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.GeomConvert import GeomConvert_BSplineSurfaceToBezierSurface
from OCP.ShapeAnalysis import ShapeAnalysis_Surface
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

sys.path.insert(0, 'import-corpus')
from occt_probe import read_shape

# OCCT's public STEP reader returns millimetres.
BUDGET_MM = 1e-4
SEPARATION_MM = 2 * BUDGET_MM
SLACK_MM = 1e-8

def children(net, axis):
    if axis:
        net = net.swapaxes(0, 1)
    left, right = [net[0]], [net[-1]]
    while len(net) > 1:
        net = (net[:-1] + net[1:]) * 0.5
        left.append(net[0])
        right.append(net[-1])
    answers = np.array(left), np.array(right[::-1])
    return [value.swapaxes(0, 1) for value in answers] if axis else answers

def spline_lower_bound(surface, point):
    panels = GeomConvert_BSplineSurfaceToBezierSurface(surface)
    pending = []
    for u in range(1, panels.NbUPatches()+1):
        for v in range(1, panels.NbVPatches()+1):
            patch = panels.Patch(u, v)
            controls = []
            for i in range(1, patch.NbUPoles()+1):
                row = []
                for j in range(1, patch.NbVPoles()+1):
                    w = patch.Weight(i, j)
                    assert w > 0 and np.isfinite(w)
                    row.append((*[x*w for x in patch.Pole(i, j).Coord()], w))
                controls.append(row)
            pending.append((np.array(controls), 0))
    lower = float('inf')
    tested = 0
    while pending:
        control, depth = pending.pop()
        tested += 1
        values = control[..., :3]/control[..., 3:]
        lo, hi = values.min(axis=(0, 1)), values.max(axis=(0, 1))
        distance = np.linalg.norm(np.maximum(np.maximum(lo-point, point-hi), 0.0))
        distance = max(0.0, distance - SLACK_MM)
        if distance > SEPARATION_MM:
            lower = min(lower, distance)
            continue
        if depth == 28:
            return None, tested
        pending.extend((net, depth+1) for net in children(control, depth % 2))
    return lower, tested

def exact_support_lower_bound(surface, point):
    while surface.DynamicType().Name() == 'Geom_RectangularTrimmedSurface':
        surface = surface.BasisSurface()
    kind = surface.DynamicType().Name()
    if kind == 'Geom_BSplineSurface':
        return kind, *spline_lower_bound(surface, np.array(point.Coord()))
    if kind not in ('Geom_CylindricalSurface','Geom_SphericalSurface','Geom_ToroidalSurface','Geom_Plane'):
        return kind, None, 0
    centre = np.array(surface.Location().Coord())
    delta = np.array(point.Coord()) - centre
    if kind == 'Geom_SphericalSurface':
        return kind, abs(np.linalg.norm(delta)-surface.Radius()) - SLACK_MM, 0
    axis = np.array(surface.Axis().Direction().Coord())
    height = delta @ axis
    radial = np.linalg.norm(delta - height*axis)
    if kind == 'Geom_CylindricalSurface':
        distance = abs(radial - surface.Radius())
    elif kind == 'Geom_ToroidalSurface':
        distance = abs(np.hypot(radial-surface.MajorRadius(), height)-surface.MinorRadius())
    else:
        distance = abs(height)
    return kind, distance - SLACK_MM, 0

def explore(shape, kind):
    iterator = TopExp_Explorer(shape, kind)
    while iterator.More():
        yield iterator.Current()
        iterator.Next()

def check(path, gap_report):
    shape, _ = read_shape(path, {})
    faces = list(explore(shape, TopAbs_FACE))
    gaps = sorted(gap_report['analytic_gaps'], key=lambda row: -row.get('gap_m',0.0))
    for gap in gaps:
        face = TopoDS.Face(faces[gap['face']])
        surface = BRep_Tool.Surface_s(face)
        edge = TopoDS.Edge(list(explore(face, TopAbs_EDGE))[gap['edge_use']])
        curve = BRepAdaptor_Curve(edge)
        projector = ShapeAnalysis_Surface(surface)
        first, last = curve.FirstParameter(), curve.LastParameter()
        probes = []
        for t in np.linspace(first, last, 513):
            p = curve.Value(t)
            uv = projector.ValueOfUV(p, 1e-10)
            probes.append((p.Distance(surface.Value(*uv.Coord())), t, p))
        gap_mm, t, p = max(probes, key=lambda probe: probe[0])
        kind, bound, panels = exact_support_lower_bound(surface, p)
        if bound is not None and bound > SEPARATION_MM:
            return {'file':path.name, **{k:gap[k] for k in ('face','edge_use','curve')},
                    'basis':kind, 'parameter':t, 'source_point_m':[x/1000 for x in p.Coord()],
                    'sampled_projection_gap_m':gap_mm/1000, 'support_lower_bound_m':bound/1000,
                    'roundoff_slack_per_bound_m':SLACK_MM/1000, 'checked_hulls':panels}
    return {'file':path.name, 'failure':'no supported lower-bound witness'}

base = Path('.referee/takeover')
for report in sorted((base/'gaps').glob('*.json')):
    print(json.dumps(check(base/'cache'/(report.stem+'.step'), json.JSONDecoder().raw_decode(report.read_text().lstrip())[0])), flush=True)
