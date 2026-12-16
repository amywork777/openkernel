"""Independent mass integration on OCCT's imported geometry.

OCCT's ordinary quadrature can mismeasure B-spline faces, including polynomial
ones with complex trims. It can underestimate rational B-spline areas
even when its reported error is tiny. Integrate their actual parameter curves
with an adaptive Green integral, splitting the inner integral at surface knots.
The same integration covers torus faces and planar caps with spline trims.
Volume, centroid and inertia use the divergence theorem on those same faces.
No OpenKernel measurement or acceptance threshold enters either calculation.
"""
import math
from dataclasses import dataclass

from OCP.BRepAdaptor import BRepAdaptor_Curve2d, BRepAdaptor_Surface
from OCP.BRepGProp import BRepGProp, BRepGProp_Face, BRepGProp_Domain, BRepGProp_Vinert
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.GeomAbs import GeomAbs_BSplineCurve, GeomAbs_BSplineSurface, GeomAbs_Torus, GeomAbs_Plane
from OCP.Geom2d import Geom2d_Line, Geom2d_TrimmedCurve
from OCP.Geom2dAPI import Geom2dAPI_InterCurveCurve, Geom2dAPI_ProjectPointOnCurve
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2d, gp_Dir2d, gp_Pnt, gp_Pnt2d, gp_Vec, gp_Vec2d


# Embedded Gauss 7 / Kronrod 15: both estimates share all evaluations.
# Nonnegative abscissa, Kronrod weight, Gauss weight (zero for added nodes).
RULE = ((.9914553711208126, .02293532201052922, 0.),
        (.9491079123427585, .06309209262997855, .1294849661688697),
        (.8648644233597691, .1047900103222502, 0.),
        (.7415311855993945, .1406532597155259, .2797053914892766),
        (.5860872354676911, .1690047266392679, 0.),
        (.4058451513773972, .1903505780647854, .3818300505051189),
        (.2077849550078985, .2044329400752989, 0.),
        (0., .2094821410847278, .4179591836734694))


# Linear polynomial rulings have at most cubic volume-moment densities.
# The smaller embedded rule still checks the nonpolynomial area density.
LINEAR_RULE = ((.9604912687080203, .1046562260264673, 0.),
               (.7745966692414834, .2684880898683334, 5./9.),
               (.4342437493468026, .4013974147759622, 0.),
               (0., .4509165386584741, 8./9.))


def integrate(function, low, high, budget, rule=RULE):
    def refine(a, b, absolute, depth):
        half, middle = (b-a)/2, (a+b)/2
        values = [(kw, gw, function(middle+half*x*sign))
                  for x, kw, gw in rule for sign in ([1.] if x == 0. else [-1., 1.])]
        fine = [half*math.fsum(w*value[i] for w, _, value in values) for i in range(11)]
        coarse = [half*math.fsum(w*value[i] for _, w, value in values if w) for i in range(11)]
        if all(math.isfinite(a) and abs(a-b) <= e+1e-11*abs(a)
               for a, b, e in zip(fine, coarse, absolute)):
            return fine
        if depth == 20 or middle in (a, b):
            raise ValueError("OCCT surface quadrature did not converge")
        budget = [x/2 for x in absolute]
        lhs = refine(a, middle, budget, depth+1)
        rhs = refine(middle, b, budget, depth+1)
        return [a+b for a, b in zip(lhs, rhs)]

    return refine(low, high, budget, 0)


def needs_span_integration(face):
    surface = BRepAdaptor_Surface(face, True)
    if surface.GetType() == GeomAbs_Torus:
        return True
    if surface.GetType() == GeomAbs_Plane:
        edges = TopExp_Explorer(face, TopAbs_EDGE)
        while edges.More():
            if BRepAdaptor_Curve2d(TopoDS.Edge(edges.Current()), face).GetType() == GeomAbs_BSplineCurve:
                return True
            edges.Next()
        return False
    if surface.GetType() != GeomAbs_BSplineSurface:
        return False
    spline = surface.BSpline()
    # Extend the rational-face correction to polynomial ruled patches.
    # General high-degree polynomial patches can exhaust this integrator's
    # work budget; retain OCCT's ordinary path for that separate class.
    return (spline.IsURational() or spline.IsVRational()
            or spline.UDegree() == 1 or spline.VDegree() == 1)


def spline_terms(face, origin, length):
    """Area and signed volume moments about a common reference point."""
    surface = BRepAdaptor_Surface(face, True)
    toroidal = surface.GetType() == GeomAbs_Torus
    planar = surface.GetType() == GeomAbs_Plane
    if planar:
        u_knots = [surface.FirstUParameter(), surface.LastUParameter()]
        v_knots = [surface.FirstVParameter(), surface.LastVParameter()]
    elif toroidal:
        def angular(low, high):
            step = math.pi / 4
            return [low] + [i*step for i in range(math.floor(low/step)+1, math.ceil(high/step))] + [high]
        u_knots = angular(surface.FirstUParameter(), surface.LastUParameter())
        v_knots = angular(surface.FirstVParameter(), surface.LastVParameter())
    else:
        spline = surface.BSpline()
        u_knots = [spline.UKnot(i) for i in range(1, spline.NbUKnots()+1)]
        v_knots = [spline.VKnot(i) for i in range(1, spline.NbVKnots()+1)]
    # Dense sweep skins can contain thousands of knot cells before any
    # adaptive refinement. Scale work with that explicit input complexity,
    # retaining a hard ceiling and the same numerical error tolerances.
    work_limit = min(8_000_000, max(2_000_000,
                                  2048 * (len(u_knots)-1) * (len(v_knots)-1)))
    # Keep the primitive in the direction with fewer spans. Outer adaptive
    # refinement then repeats a short integral instead of the whole long rail.
    transpose = len(v_knots) > len(u_knots)
    v_low, v_high = ((surface.FirstUParameter(), surface.LastUParameter()) if transpose
                     else (surface.FirstVParameter(), surface.LastVParameter()))
    knots = u_knots if transpose else v_knots
    linear = planar or (not toroidal and ((spline.UDegree() == 1 and not spline.IsURational()) if transpose
                                        else (spline.VDegree() == 1 and not spline.IsVRational())))
    inner_rule = LINEAR_RULE if linear else RULE
    scales = [length**2, length**3] + [length**4]*3 + [length**5]*6
    face_sign = -1 if face.Orientation() == TopAbs_REVERSED else 1
    point, du, dv = gp_Pnt(), gp_Vec(), gp_Vec()
    evaluations = 0

    def density(u, v):
        nonlocal evaluations
        evaluations += 1
        if evaluations > work_limit:
            raise ValueError("OCCT surface quadrature exceeded its work limit")
        surface.D1(v, u, point, du, dv) if transpose else surface.D1(u, v, point, du, dv)
        normal = du.Crossed(dv)
        x, y, z = [point.Coord(i)-origin.Coord(i) for i in range(1, 4)]
        dot = face_sign*(x*normal.X()+y*normal.Y()+z*normal.Z())
        return [normal.Magnitude(), dot/3, dot*x/4, dot*y/4, dot*z/4,
                dot*x*x/5, dot*y*y/5, dot*z*z/5, dot*x*y/5, dot*x*z/5, dot*y*z/5]

    def strip(u, v):
        low, high = sorted((v_low, v))
        if low == high:
            return [0.]*11
        stops = [low] + [k for k in knots if low < k < high] + [high]
        parts = [integrate(lambda t: density(u, t), a, b,
                           [s*1e-13*(b-a)/(v_high-v_low) for s in scales], inner_rule)
                 for a, b in zip(stops, stops[1:])]
        sign = 1 if v >= v_low else -1
        return [sign*math.fsum(p[i] for p in parts) for i in range(11)]

    edges = []
    iterator = TopExp_Explorer(face, TopAbs_EDGE)
    while iterator.More():
        edges.append(TopoDS.Edge(iterator.Current()))
        iterator.Next()
    if not edges or not (v_high > v_low and length > 0):
        raise ValueError("unbounded or degenerate integrated face")
    terms = []
    for edge in edges:
        curve = BRepAdaptor_Curve2d(edge, face)
        low, high = curve.FirstParameter(), curve.LastParameter()
        if high == low:
            continue
        stops = [low, high]
        if curve.GetType() == GeomAbs_BSplineCurve:
            basis = curve.BSpline()
            stops.extend(basis.Knot(i) for i in range(1, basis.NbKnots()+1)
                         if low < basis.Knot(i) < high)
        # A trim can cross surface knots between its own curve knots.
        # Split those crossings explicitly: refining a discontinuous
        # derivative by binary subdivision alone can stall near a knot.
        trimmed = Geom2d_TrimmedCurve(curve.Curve(), low, high)
        for axis, breaks in enumerate((u_knots, v_knots)):
            for knot in breaks[1:-1]:
                location = gp_Pnt2d(knot, 0.) if axis == 0 else gp_Pnt2d(0., knot)
                direction = gp_Dir2d(0., 1.) if axis == 0 else gp_Dir2d(1., 0.)
                line = Geom2d_Line(gp_Ax2d(location, direction))
                intersection = Geom2dAPI_InterCurveCurve(trimmed, line, 1e-12)
                for i in range(1, intersection.NbPoints()+1):
                    projection = Geom2dAPI_ProjectPointOnCurve(intersection.Point(i), trimmed)
                    for j in range(1, projection.NbPoints()+1):
                        t = projection.Parameter(j)
                        if low < t < high and projection.Distance(j) <= 1e-10:
                            stops.append(t)
        stops = sorted(set(stops))
        uv, derivative = gp_Pnt2d(), gp_Vec2d()

        def flux(t):
            curve.D1(t, uv, derivative)
            # Green's theorem: -integral G(u,v) du, G = integral J(u,s) ds.
            # Swapping chart axes reverses the boundary orientation.
            a, b, speed = ((uv.Y(), uv.X(), derivative.Y()) if transpose
                           else (uv.X(), uv.Y(), -derivative.X()))
            return [speed*x for x in strip(a, b)] if speed else [0.]*11

        sign = face_sign * (-1 if edge.Orientation() == TopAbs_REVERSED else 1)
        for a, b in zip(stops, stops[1:]):
            part = integrate(flux, a, b, [s*1e-12*(b-a)/(high-low)/len(edges) for s in scales])
            terms.append([sign*x for x in part])
    result = [math.fsum(part[i] for part in terms) for i in range(11)]
    if not math.isfinite(result[0]) or result[0] <= 0:
        raise ValueError("invalid integrated face area")
    return result


def reference(shape):
    bounds = Bnd_Box()
    BRepBndLib.Add_s(shape, bounds)
    low, high = bounds.CornerMin(), bounds.CornerMax()
    origin = gp_Pnt(*[(low.Coord(i)+high.Coord(i))/2 for i in range(1, 4)])
    return origin, low.Distance(high)


def spline_area(face):
    origin, length = reference(face)
    return spline_terms(face, origin, length)[0]


@dataclass(frozen=True)
class Properties:
    volume: float
    area: float
    centre: tuple
    inertia: tuple
    method: str


def properties(shape):
    """Return volume properties, area and method; preserve the ordinary fast path."""
    faces = []
    iterator = TopExp_Explorer(shape, TopAbs_FACE)
    while iterator.More():
        faces.append(TopoDS.Face(iterator.Current()))
        iterator.Next()
    integrated = [needs_span_integration(face) for face in faces]
    volume, area = GProp_GProps(), GProp_GProps()
    if not any(integrated):
        BRepGProp.VolumeProperties_s(shape, volume, 1e-14)
        BRepGProp.SurfaceProperties_s(shape, area, 1e-11)
        matrix = volume.MatrixOfInertia()
        return Properties(volume.Mass(), area.Mass(), volume.CentreOfMass().Coord(),
                          tuple(matrix.Value(i, j) for i in range(1, 4) for j in range(1, 4)),
                          "ordinary")

    origin, length = reference(shape)
    terms = []
    for face, is_spline in zip(faces, integrated):
        if is_spline:
            terms.append(spline_terms(face, origin, length))
            continue
        # Every face bounds a signed cone with the same apex. Its central
        # tensor is converted to moments about that common point before sum.
        support = BRepGProp_Face(face, False)
        domain = BRepGProp_Domain(face)
        part = BRepGProp_Vinert(support, domain, origin, 1e-14)
        area = GProp_GProps()
        BRepGProp.SurfaceProperties_s(face, area, 1e-11)
        mass, centre, tensor = part.Mass(), part.CentreOfMass(), part.MatrixOfInertia()
        x, y, z = [centre.Coord(i)-origin.Coord(i) for i in range(1, 4)]
        xx = (tensor.Value(2, 2)+tensor.Value(3, 3)-tensor.Value(1, 1))/2 + mass*x*x
        yy = (tensor.Value(1, 1)+tensor.Value(3, 3)-tensor.Value(2, 2))/2 + mass*y*y
        zz = (tensor.Value(1, 1)+tensor.Value(2, 2)-tensor.Value(3, 3))/2 + mass*z*z
        terms.append([area.Mass(), mass, mass*x, mass*y, mass*z, xx, yy, zz,
                      mass*x*y-tensor.Value(1, 2), mass*x*z-tensor.Value(1, 3),
                      mass*y*z-tensor.Value(2, 3)])
    area, mass, mx, my, mz, xx, yy, zz, xy, xz, yz = [
        math.fsum(part[i] for part in terms) for i in range(11)]
    if not math.isfinite(mass) or mass <= 0:
        raise ValueError("invalid integrated solid volume")
    x, y, z = mx/mass, my/mass, mz/mass
    xx, yy, zz = xx-mass*x*x, yy-mass*y*y, zz-mass*z*z
    xy, xz, yz = mass*x*y-xy, mass*x*z-xz, mass*y*z-yz
    centre = tuple(origin.Coord(i)+v for i, v in enumerate((x, y, z), 1))
    return Properties(mass, area, centre,
                      (yy+zz, xy, xz, xy, xx+zz, yz, xz, yz, xx+yy), "spline-span")
