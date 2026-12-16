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
    from OCP.TopoDS import TopoDS
    solids = TopTools_IndexedMapOfShape()
    TopExp.MapShapes_s(shape, TopAbs_SOLID, solids)
    volumes = []
    for i in range(1, solids.Extent()+1):
        volume = GProp_GProps()
        error = BRepGProp.VolumeProperties_s(TopoDS.Solid(solids.FindKey(i)), volume, 1e-14, True, False)
        centre = volume.CentreOfMass()
        volumes.append((volume.Mass(), [centre.X(), centre.Y(), centre.Z()], error))
    import math
    total = math.fsum(v for v, _, _ in volumes)
    centre = [math.fsum(v*c[i] for v,c,_ in volumes)/total/1000 for i in range(3)] if total else [0.,0.,0.]
    area = GProp_GProps()
    area_error = BRepGProp.SurfaceProperties_s(shape, area, 1e-11, False)
    if not total and area.Mass():
        c = area.CentreOfMass()
        centre = [c.X()/1000, c.Y()/1000, c.Z()/1000]
    result.update(volume=total/1e9, area=area.Mass()/1e6,
                  volume_integration_error=max((e for _,_,e in volumes), default=0.),
                  area_integration_error=area_error, centre=centre)
    return result


def read_shape(source):
    """Match native definition selection for independent parts; preserve assemblies."""
    from OCP.STEPControl import STEPControl_Reader
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.Interface import Interface_Static
    reader = STEPControl_Reader()
    Interface_Static.SetCVal_s('xstep.cascade.unit', 'MM')
    if reader.ReadFile(str(source)) != IFSelect_RetDone or reader.TransferRoots() == 0:
        raise ValueError('OCCT STEP transfer failed')
    model = reader.StepModel()
    entities = [model.Value(i) for i in range(1, model.NbEntities()+1)]
    if any(e.DynamicType().Name() == 'StepRepr_NextAssemblyUsageOccurrence' for e in entities):
        return reader.OneShape(), 'placed assembly roots'
    from OCP.STEPConstruct import STEPConstruct_UnitContext
    from OCP.StepData import StepData_Factors
    from OCP.StepToTopoDS import StepToTopoDS_Builder, StepToTopoDS_NMTool
    from OCP.BRep import BRep_Builder
    from OCP.TopoDS import TopoDS_Compound
    units = set()
    for e in entities:
        if e.DynamicType().Name() not in ('StepShape_AdvancedBrepShapeRepresentation', 'StepShape_ManifoldSurfaceShapeRepresentation', 'StepShape_ShapeRepresentation'):
            continue
        if not any(e.ItemsValue(i).DynamicType().Name() in
                   ('StepShape_ManifoldSolidBrep','StepShape_BrepWithVoids','StepShape_ShellBasedSurfaceModel')
                   for i in range(1,e.NbItems()+1)):
            continue
        context = e.ContextOfItems()
        if not hasattr(context, 'GlobalUnitAssignedContext'):
            continue
        convert = STEPConstruct_UnitContext()
        if convert.ComputeFactors(context.GlobalUnitAssignedContext()) != 0:
            raise ValueError('OCCT unit conversion failed')
        units.add((convert.LengthFactor(), convert.PlaneAngleFactor(), convert.SolidAngleFactor()))
    if len(units) != 1:
        raise ValueError('independent-definition comparison requires one geometry unit context')
    factors = StepData_Factors()
    factors.InitializeFactors(*next(iter(units)))
    compound = TopoDS_Compound()
    builder = BRep_Builder()
    builder.MakeCompound(compound)
    count = 0
    for e in entities:
        kind = e.DynamicType().Name()
        if kind not in ('StepShape_ManifoldSolidBrep','StepShape_BrepWithVoids','StepShape_ShellBasedSurfaceModel'):
            continue
        transfer = StepToTopoDS_Builder()
        from OCP.Transfer import Transfer_TransientProcess
        process = Transfer_TransientProcess()
        process.SetModel(model)
        if kind == 'StepShape_ShellBasedSurfaceModel':
            transfer.Init(e, process, StepToTopoDS_NMTool(), factors)
        else:
            transfer.Init(e, process, factors)
        if not transfer.IsDone() or transfer.Value().IsNull():
            raise ValueError('OCCT independent body transfer failed')
        from OCP.ShapeFix import ShapeFix_Shape
        fix = ShapeFix_Shape(transfer.Value())
        fix.Perform()
        builder.Add(compound, fix.Shape())
        count += 1
    if count == 0:
        raise ValueError('no independently transferable B-rep')
    return compound, 'all independent B-rep definitions; OCCT ShapeFix transfer preparation'


def probe(source, healed, tolerance):
    from OCP.STEPControl import STEPControl_Writer, STEPControl_AsIs
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.Interface import Interface_Static
    from OCP.ShapeFix import ShapeFix_Shape
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    shape, selection = read_shape(source)
    import OCP
    report = {'occt_version': getattr(OCP, '__version__', 'unknown'), 'selection': selection, 'original': measure(shape), 'tolerance_m': tolerance, 'stages': []}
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
