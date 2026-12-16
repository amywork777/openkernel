"""Local OCCT referee; never used inside the native kernel.

OCCT STEP transfer already performs its own repairs. Explicit healing is
reported separately and must never be counted as native healing.
"""
import argparse
import json
from pathlib import Path


def measure(shape):
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.TopAbs import TopAbs_SOLID, TopAbs_FACE, TopAbs_EDGE, TopAbs_VERTEX
    from OCP.TopExp import TopExp
    try:
        from OCP.collections import IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as TopTools_IndexedMapOfShape
    except ImportError:
        from OCP.TopTools import TopTools_IndexedMapOfShape
    result = {'valid': BRepCheck_Analyzer(shape).IsValid()}
    for name, kind in [('solids', TopAbs_SOLID), ('faces', TopAbs_FACE),
                       ('edges', TopAbs_EDGE), ('vertices', TopAbs_VERTEX)]:
        index = TopTools_IndexedMapOfShape()
        TopExp.MapShapes_s(shape, kind, index)
        result[name] = index.Extent()
    volume, area = GProp_GProps(), GProp_GProps()
    volume_error = BRepGProp.VolumeProperties_s(shape, volume, 1e-9, True, False)
    area_error = BRepGProp.SurfaceProperties_s(shape, area, 1e-9, False)
    centre = volume.CentreOfMass()
    result.update(volume=volume.Mass()/1e9, area=area.Mass()/1e6,
                  volume_integration_error=volume_error, area_integration_error=area_error,
                  centre=[centre.X()/1000, centre.Y()/1000, centre.Z()/1000])
    return result


def probe(source, healed, tolerance):
    from OCP.STEPControl import STEPControl_Reader, STEPControl_Writer, STEPControl_AsIs
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.Interface import Interface_Static
    from OCP.ShapeFix import ShapeFix_Shape
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    reader = STEPControl_Reader()
    Interface_Static.SetCVal_s('xstep.cascade.unit', 'MM')
    if reader.ReadFile(str(source)) != IFSelect_RetDone or reader.TransferRoots() == 0:
        raise ValueError('OCCT STEP transfer failed')
    shape = reader.OneShape()
    import OCP
    report = {'occt_version': getattr(OCP, '__version__', 'unknown'), 'original': measure(shape), 'tolerance_m': tolerance, 'stages': []}
    # ShapeFix handles wire orientation, tolerances, small edges and missing
    # pcurves where OCCT supports them. No guarantee of individual repairs.
    fix = ShapeFix_Shape(shape)
    fix.SetPrecision(tolerance*1000)
    fix.SetMaxTolerance(tolerance*1000)
    fix.Perform()
    shape = fix.Shape()
    report['stages'].append({'operation': 'ShapeFix', **measure(shape)})
    sew = BRepBuilderAPI_Sewing(tolerance*1000)
    sew.Add(shape)
    sew.Perform()
    candidate = sew.SewedShape()
    # Sewing may demote solids to shells; do not silently replace a solid.
    if measure(candidate)['solids'] == measure(shape)['solids']:
        shape = candidate
        accepted = True
    else:
        accepted = False
    report['stages'].append({'operation': 'sew', 'accepted': accepted, **measure(candidate)})
    unify = ShapeUpgrade_UnifySameDomain(shape, True, True, False)
    unify.Build()
    shape = unify.Shape()
    report['stages'].append({'operation': 'unify_same_domain', **measure(shape)})
    writer = STEPControl_Writer()
    Interface_Static.SetCVal_s('write.step.unit', 'MM')
    if writer.Transfer(shape, STEPControl_AsIs) != IFSelect_RetDone:
        raise ValueError('OCCT healed STEP transfer failed')
    if writer.Write(str(healed)) != IFSelect_RetDone:
        raise ValueError('OCCT healed STEP write failed')
    report['healed'] = measure(shape)
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('source', type=Path)
    parser.add_argument('healed', type=Path)
    parser.add_argument('result', type=Path)
    parser.add_argument('--tolerance', type=float, default=1e-7)
    args = parser.parse_args()
    args.result.write_text(json.dumps(probe(args.source, args.healed, args.tolerance), indent=2, allow_nan=False)+'\n')
