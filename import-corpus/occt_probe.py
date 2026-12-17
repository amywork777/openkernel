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


def rectangular_spline_face(face):
    """Recognize a single rectangular wire from line/control-hull pcurves.

    Coordinate comparisons allow floating-point rounding, not model tolerance.
    Monotone control coordinates exclude backtracking spline boundary trims.
    """
    import math
    from OCP.BRep import BRep_Tool
    from OCP.BRepTools import BRepTools
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_WIRE, TopAbs_FORWARD, TopAbs_REVERSED
    from OCP.TopoDS import TopoDS
    face = TopoDS.Face(face.Oriented(TopAbs_FORWARD))
    surface = BRep_Tool.Surface_s(face)
    if surface.DynamicType().Name() != 'Geom_BSplineSurface':
        return None
    bounds = BRepTools.UVBounds_s(face)
    spans = [bounds[1]-bounds[0], bounds[3]-bounds[2]]
    if min(spans) <= 0 or not all(math.isfinite(x) for x in bounds):
        return None
    eps = [128*math.ulp(max(abs(bounds[2*i]), abs(bounds[2*i+1]), spans[i])) for i in range(2)]
    wires = TopExp_Explorer(face, TopAbs_WIRE)
    if not wires.More():
        return None
    wires.Next()
    if wires.More():
        return None
    edges = TopExp_Explorer(face, TopAbs_EDGE)
    sides, signed_area = {}, 0.
    while edges.More():
        edge = TopoDS.Edge(edges.Current())
        curve = BRep_Tool.CurveOnSurface_s(edge, face, 0., 0.)
        if curve is None:
            return None
        kind = curve.DynamicType().Name()
        if kind not in ('Geom2d_Line', 'Geom2d_BSplineCurve'):
            return None
        first, last = BRep_Tool.Range_s(edge, face)
        p, q = curve.Value(first), curve.Value(last)
        p, q = [p.X(), p.Y()], [q.X(), q.Y()]
        poles = [] if kind == 'Geom2d_Line' else [(curve.Pole(i).X(), curve.Pole(i).Y()) for i in range(1, curve.NbPoles()+1)]
        found = False
        for axis in range(2):
            other = 1-axis
            for side in range(2):
                value = bounds[2*axis+side]
                low, high = sorted([p[other], q[other]])
                if (max(abs(p[axis]-value), abs(q[axis]-value)) > eps[axis]
                        or low < bounds[2*other]-eps[other]
                        or high > bounds[2*other+1]+eps[other]
                        or high-low <= eps[other]):
                    continue
                if any(abs(c[axis]-value) > eps[axis] for c in poles):
                    continue
                direction = 1 if q[other] > p[other] else -1
                if any((d[other]-c[other])*direction < -eps[other] for c, d in zip(poles, poles[1:])):
                    continue
                sides.setdefault((axis, side), []).append((low, high))
                found = True
        if not found:
            return None
        orientation = edge.Orientation()
        if orientation not in (TopAbs_FORWARD, TopAbs_REVERSED):
            return None
        direction = -1 if orientation == TopAbs_REVERSED else 1
        signed_area += direction*((p[0]-bounds[0])*(q[1]-bounds[2])-(q[0]-bounds[0])*(p[1]-bounds[2]))
        edges.Next()
    if len(sides) != 4 or signed_area <= 0:
        return None  # The bounded rectangle, never its periodic complement.
    for (axis, _), segments in sides.items():
        other = 1-axis
        end = bounds[2*other]
        for low, high in sorted(segments):
            if abs(low-end) > eps[other]:
                return None  # A gap or overlapping coverage is not a rectangle.
            end = high
        if abs(end-bounds[2*other+1]) > eps[other]:
            return None
    return surface, bounds


def gauss_rule(order):
    """Gauss-Legendre nodes/weights generated with the standard recurrence."""
    import math
    rule = []
    for i in range(1, order+1):
        x = math.cos(math.pi*(i-.25)/(order+.5))
        for _ in range(30):
            p, q = 1., 0.
            for j in range(1, order+1):
                p, q = ((2*j-1)*x*p-(j-1)*q)/j, p
            derivative = order*(x*p-q)/(x*x-1)
            step = p/derivative
            x -= step
            if abs(step) < 2e-16:
                break
        rule.append((x, 2/((1-x*x)*derivative*derivative)))
    return rule


def spline_rectangle_area(surface, bounds, evaluation_budget=200000):
    """Knot-panel quadrature with a convergence estimate, not a certificate.

    Return square metres only when mixed quadrature orders agree on every panel. Work is bounded;
    unresolved panels keep the existing referee measurement.
    """
    import math
    from OCP.gp import gp_Pnt, gp_Vec
    u0, u1, v0, v1 = bounds
    us = [u0]+[surface.UKnot(i) for i in range(1, surface.NbUKnots()+1) if u0 < surface.UKnot(i) < u1]+[u1]
    vs = [v0]+[surface.VKnot(i) for i in range(1, surface.NbVKnots()+1) if v0 < surface.VKnot(i) < v1]+[v1]
    point, du, dv = gp_Pnt(), gp_Vec(), gp_Vec()
    rules = {order: gauss_rule(order) for order in (12, 24)}
    def panel(a, b, c, d, nu, nv):
        terms = []
        for u, wu in rules[nu]:
            for v, wv in rules[nv]:
                surface.D1((a+b+u*(b-a))/2, (c+d+v*(d-c))/2, point, du, dv)
                terms.append(wu*wv*du.Crossed(dv).Magnitude()*(b-a)*(d-c)/4e6)
        return math.fsum(terms)
    pending = [(a, b, c, d, 0) for a, b in zip(us, us[1:]) for c, d in zip(vs, vs[1:])]
    used, subdivisions = 0, 0
    accepted, errors = [], []
    while pending:
        a, b, c, d, depth = pending.pop()
        # Mixed orders isolate the direction needing refinement. This avoids
        # multiplying work in the smooth direction of a narrow or ruled face.
        required = 24*24 + 2*12*24
        if used+required > evaluation_budget:
            return None, dict(status='work_limit', evaluations=used, subdivisions=subdivisions)
        fine = panel(a, b, c, d, 24, 24)
        along_u = panel(a, b, c, d, 12, 24)
        along_v = panel(a, b, c, d, 24, 12)
        used += required
        if not all(math.isfinite(x) for x in [fine, along_u, along_v]) or fine < 0:
            return None, dict(status='invalid_integral', evaluations=used)
        error_u, error_v = abs(fine-along_u), abs(fine-along_v)
        error = error_u+error_v
        fraction = (b-a)/(u1-u0)*(d-c)/(v1-v0)
        if error <= max(1e-14*fraction, abs(fine)*1e-10):
            accepted.append(fine)
            errors.append(error)
            continue
        if depth == 20:
            return None, dict(status='unresolved', evaluations=used, estimated_error_m2=error, subdivisions=subdivisions)
        if error_u >= error_v:
            middle = (a+b)/2
            children = [(a, middle, c, d, depth+1), (middle, b, c, d, depth+1)]
        else:
            middle = (c+d)/2
            children = [(a, b, c, middle, depth+1), (a, b, middle, d, depth+1)]
        pending.extend(children)
        subdivisions += 1
    value = math.fsum(accepted)
    if value <= 0:
        return None, dict(status='invalid_integral', evaluations=used)
    return value, dict(status='converged', evaluations=used, order=24, subdivisions=subdivisions,
                       panels=len(accepted), estimated_error_m2=math.fsum(errors))


def refine_rectangular_areas(shape, measurement):
    """Refine supported solid-face areas without changing topology or geometry."""
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopAbs import TopAbs_FACE
    from OCP.TopoDS import TopoDS
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    if not measurement['valid'] or not measurement['volume']:
        return []  # Sheet area centroids require a separate moment integration.
    explorer = TopExp_Explorer(shape, TopAbs_FACE)
    operations, index, remaining = [], 0, 1000000
    while explorer.More():
        face = TopoDS.Face(explorer.Current())
        rectangle = rectangular_spline_face(face)
        if rectangle is not None:
            area, details = spline_rectangle_area(*rectangle, min(200000, remaining))
            remaining -= details['evaluations']
            details['face'] = index
            if area is not None:
                old = GProp_GProps()
                BRepGProp.SurfaceProperties_s(face, old, 1e-11, False)
                old_area = old.Mass()/1e6
                measurement['area'] += area-old_area
                details.update(original_area_m2=old_area, refined_area_m2=area)
            operations.append(details)
        index += 1
        explorer.Next()
    return operations


def apply_declared_uncertainty(shape, tolerance_mm):
    """Honor STEP connection uncertainty without moving curves or vertices."""
    from OCP.BRep import BRep_Tool, BRep_Builder
    from OCP.TopExp import TopExp
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_VERTEX
    from OCP.TopoDS import TopoDS
    from OCP.collections import IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as Index
    builder = BRep_Builder()
    for kind in [TopAbs_EDGE, TopAbs_VERTEX]:
        index = Index()
        TopExp.MapShapes_s(shape, kind, index)
        for i in range(1, index.Extent()+1):
            if kind == TopAbs_EDGE:
                edge = TopoDS.Edge(index.FindKey(i))
                builder.UpdateEdge(edge, max(tolerance_mm, BRep_Tool.Tolerance_s(edge)))
            else:
                vertex = TopoDS.Vertex(index.FindKey(i))
                builder.UpdateVertex(vertex, max(tolerance_mm, BRep_Tool.Tolerance_s(vertex)))


def read_shape(source, preparation=None):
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
    uncertainties = set()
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
        if preparation is not None and hasattr(context, 'GlobalUncertaintyAssignedContext'):
            assigned = context.GlobalUncertaintyAssignedContext()
            if assigned is not None:
                for i in range(1, assigned.NbUncertainty()+1):
                    uncertainty = assigned.UncertaintyValue(i)
                    unit = STEPConstruct_UnitContext()
                    if unit.ComputeFactors(uncertainty.UnitComponent().NamedUnit()) == 0 and unit.LengthDone():
                        uncertainties.add(uncertainty.ValueComponent()*unit.LengthFactor())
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
        elif kind == 'StepShape_BrepWithVoids':
            # OCP's positional overload resolution picks ManifoldSolidBrep
            # first and silently drops cavity shells. Select the void overload.
            transfer.Init(theBRepWithVoids=e, theTP=process, theLocalFactors=factors)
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
    if preparation is not None and len(uncertainties) == 1:
        import math
        tolerance_mm = next(iter(uncertainties))
        if math.isfinite(tolerance_mm) and tolerance_mm > 0:
            apply_declared_uncertainty(compound, tolerance_mm)
            preparation['declared_connection_uncertainty_m'] = tolerance_mm/1000
    return compound, 'all independent B-rep definitions; OCCT ShapeFix transfer preparation'


def prepare_measurement(shape):
    """Repair transfer pcurves and split periodic integration seams.

    Keep the raw transfer measurement. This is reference preparation, never a
    native repair. The lift check is sampled (65 points), not a certificate.
    """
    import math
    from OCP.BRep import BRep_Tool, BRep_Builder
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.GeomProjLib import GeomProjLib
    from OCP.Standard import Standard_Failure
    from OCP.TopExp import TopExp
    from OCP.TopAbs import TopAbs_FACE, TopAbs_EDGE
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Vec2d
    from OCP.collections import IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as Index
    candidate = shape
    faces = Index()
    TopExp.MapShapes_s(candidate, TopAbs_FACE, faces)
    extrusion_count = sum(BRep_Tool.Surface_s(TopoDS.Face(faces.FindKey(i))).DynamicType().Name()
                          == 'Geom_SurfaceOfLinearExtrusion' for i in range(1, faces.Extent()+1))
    extrusion_conversion = dict(faces=extrusion_count, status='not_needed')
    if extrusion_count:
        # OCCT's direct swept-surface integrator can miss profile knot spans.
        # This exact representation change preserves the parameterisation and
        # exposes those spans to spline integration; no geometry is fitted.
        from OCP.ShapeCustom import ShapeCustom
        try:
            converted = ShapeCustom.ConvertToBSpline_s(shape, True, False, False, False)
            if BRepCheck_Analyzer(converted).IsValid():
                candidate = converted
                extrusion_conversion['status'] = 'converted'
            else:
                extrusion_conversion['status'] = 'rejected_invalid'
        except (RuntimeError, Standard_Failure):
            extrusion_conversion['status'] = 'unsupported'
        faces = Index()
        TopExp.MapShapes_s(candidate, TopAbs_FACE, faces)
    builder = BRep_Builder()
    repairs = []
    crossing = False
    for i in range(1, faces.Extent()+1):
        face = TopoDS.Face(faces.FindKey(i))
        surface = BRep_Tool.Surface_s(face)
        edges = Index()
        TopExp.MapShapes_s(face, TopAbs_EDGE, edges)
        for j in range(1, edges.Extent()+1):
            edge = TopoDS.Edge(edges.FindKey(j))
            curve = BRep_Tool.Curve_s(edge, 0., 0.)
            if curve is None:
                continue
            first, last = BRep_Tool.Range_s(edge)
            if (curve.DynamicType().Name() == 'Geom_BSplineCurve' and curve.IsPeriodic()
                    and (first < curve.FirstParameter() or last > curve.LastParameter())):
                crossing = True
            # Reprojection is restricted to analytic circle/support pairs;
            # periodic spline trims are handled by seam splitting below.
            if (curve.DynamicType().Name() != 'Geom_Circle' or
                    surface.DynamicType().Name() not in
                    ('Geom_SphericalSurface', 'Geom_CylindricalSurface')):
                continue
            if BRep_Tool.IsClosed_s(edge, face):
                continue  # Do not lose the second pcurve of a seam.
            pc = BRep_Tool.CurveOnSurface_s(edge, face, 0., 0.)
            def error(pcurve):
                if pcurve is None:
                    return math.inf
                distances = []
                for k in range(65):
                    t = first+(last-first)*k/64
                    uv = pcurve.Value(t)
                    distances.append(surface.Value(uv.X(), uv.Y()).Distance(curve.Value(t)))
                return max(distances)
            try:
                before = error(pc)
                if before <= 1e-6:  # mm: one nanometre lift accuracy
                    continue
                new = GeomProjLib.Curve2d_s(curve, first, last, surface, 1e-10)
                after = error(new)
                if after > 1e-6 or not after < before:
                    continue
                if pc is not None:
                    oldmid, mid = pc.Value((first+last)/2), new.Value((first+last)/2)
                    du = surface.UPeriod()*round((oldmid.X()-mid.X())/surface.UPeriod()) if surface.IsUPeriodic() else 0.
                    dv = surface.VPeriod()*round((oldmid.Y()-mid.Y())/surface.VPeriod()) if surface.IsVPeriodic() else 0.
                    new.Translate(gp_Vec2d(du, dv))
                builder.UpdateEdge(edge, new, face, BRep_Tool.Tolerance_s(edge))
                repairs.append(dict(face=i-1, edge=j-1, before_m=before/1000, after_m=after/1000))
            except (RuntimeError, Standard_Failure):
                continue  # Unsupported projections retain the original trim.
    operations = dict(extrusion_spline_conversion=extrusion_conversion, pcurve_lift_samples=65, rebuilt_pcurves=repairs,
                      split_periodic_seams=False)
    if crossing:
        from OCP.ShapeUpgrade import ShapeUpgrade_ShapeDivideClosedEdges
        divide = ShapeUpgrade_ShapeDivideClosedEdges(candidate)
        divide.SetNbSplitPoints(8)
        divide.Perform()
        candidate = divide.Result()
        operations['split_periodic_seams'] = True
    if repairs or crossing:
        from OCP.ShapeFix import ShapeFix_Shape
        fix = ShapeFix_Shape(candidate)
        fix.SetPrecision(1e-7)
        fix.SetMaxTolerance(1e-6)
        fix.Perform()
        candidate = fix.Shape()
        operations['post_projection_shape_fix_max_tolerance_m'] = 1e-9
    operations['accepted'] = BRepCheck_Analyzer(candidate).IsValid()
    return candidate, operations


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
    # Use an independent transfer: OCCT shape copies can change periodic
    # pcurve sharing and thus the closed-edge splitter's integration result.
    context_preparation = {}
    reference_input, _ = read_shape(source, context_preparation)
    reference, preparation = prepare_measurement(reference_input)
    preparation.update(context_preparation)
    report['reference_candidate'] = measure(reference)
    preparation['rectangular_area_refinement'] = refine_rectangular_areas(reference, report['reference_candidate'])
    report['reference'] = report['reference_candidate'] if preparation['accepted'] else report['original']
    report['reference_preparation'] = preparation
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
