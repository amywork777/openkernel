"""Local OCP-only regressions: run with the offline referee's Python."""
import math
import unittest

from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                               BRepBuilderAPI_MakePolygon, BRepBuilderAPI_NurbsConvert,
                               BRepBuilderAPI_Sewing,
                               BRepBuilderAPI_Transform)
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.BRepLib import BRepLib
from OCP.BRepPrimAPI import BRepPrimAPI_MakeSphere, BRepPrimAPI_MakeTorus
from OCP.BRepTools import BRepTools
from OCP.Geom import Geom_BSplineSurface
from OCP.GProp import GProp_GProps
from OCP.TopoDS import TopoDS
from OCP.collections import Array1_double, Array1_int, Array2_double, Array2_gp_Pnt
from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt, gp_Trsf

from occt_mass import LINEAR_RULE, RULE, properties, spline_area


def array(values, kind):
    result = kind(1, len(values))
    for i, value in enumerate(values, 1):
        result.SetValue(i, value)
    return result


def surface(origin=(0., 0., 0.), u=(15., 0., 0.), v=(0., 20., 0.)):
    poles, weights = Array2_gp_Pnt(1, 7, 1, 3), Array2_double(1, 7, 1, 3)
    for i, wu in enumerate([.4, 1.8, .7, 2.2, .6, 1.3, .8]):
        for j, wv in enumerate([.3, 2., .7]):
            p = [origin[k]+i/6*u[k]+j/2*v[k] for k in range(3)]
            poles.SetValue(i+1, j+1, gp_Pnt(*p))
            weights.SetValue(i+1, j+1, wu*wv)
    return Geom_BSplineSurface(
        poles, weights, array([0., .2, .5, .8, 1.], Array1_double),
        array([0., 1.], Array1_double), array([4, 1, 1, 1, 4], Array1_int),
        array([3, 3], Array1_int), 3, 2)


def face(net):
    return BRepBuilderAPI_MakeFace(net, 0., 1., 0., 1., 1e-7).Face()


class RationalMass(unittest.TestCase):
    def test_embedded_rule_polynomial_moments(self):
        for rule, degrees in [(RULE, (23, 13)), (LINEAR_RULE, (11, 5))]:
            for column, maximum in enumerate(degrees, 1):
                for degree in range(maximum+1):
                    actual = math.fsum(row[column]*(sign*row[0])**degree
                                       for row in rule
                                       for sign in ([1.] if row[0] == 0. else [-1., 1.]))
                    expected = 0. if degree % 2 else 2./(degree+1)
                    self.assertAlmostEqual(actual, expected, delta=2e-15)

    def test_linear_rulings_keep_nonpolynomial_area_accuracy(self):
        # S(u,v) = (u,v,2uv), whose Jacobian is sqrt(1+4u^2+4v^2).
        poles = Array2_gp_Pnt(1, 2, 1, 2)
        for i in range(2):
            for j in range(2):
                poles.SetValue(i+1, j+1, gp_Pnt(float(i), float(j), float(2*i*j)))
        knots, multiplicities = array([0., 1.], Array1_double), array([2, 2], Array1_int)
        net = Geom_BSplineSurface(poles, knots, knots, multiplicities, multiplicities, 1, 1)
        expected = (12.+14.*math.asinh(2./math.sqrt(5.))-math.atan(4./3.))/12.
        self.assertAlmostEqual(spline_area(face(net)), expected, delta=1e-11)

    def test_polynomial_parabolic_prism_has_analytic_moments(self):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
        from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
        from OCP.Geom import Geom_BezierCurve
        from OCP.collections import Array1_gp_Pnt
        from OCP.gp import gp_Vec
        # 0 <= x,y <= 1 and 0 <= z <= x^2; all moments have closed forms.
        poles = array([gp_Pnt(0., 0., 0.), gp_Pnt(.5, 0., 0.), gp_Pnt(1., 0., 1.)],
                      Array1_gp_Pnt)
        wire = BRepBuilderAPI_MakeWire()
        wire.Add(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(1., 0., 1.), gp_Pnt(1., 0., 0.)).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(1., 0., 0.), gp_Pnt(0., 0., 0.)).Edge())
        prism = BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(wire.Wire()).Face(),
                                    gp_Vec(0., 1., 0.)).Shape()
        body = BRepBuilderAPI_NurbsConvert(prism, True).Shape()
        self.assertTrue(BRepCheck_Analyzer(body).IsValid())
        props = properties(body)
        self.assertEqual(props.method, 'spline-span')
        self.assertAlmostEqual(props.volume, 1./3., delta=1e-11)
        area = 8./3. + math.sqrt(5.)/2. + math.asinh(2.)/4.
        self.assertAlmostEqual(props.area, area, delta=1e-10)
        self.assertLess(math.dist(props.centre, (.75, .5, .3)), 1e-10)
        xx, yy, zz = 1./80., 1./36., 1./21.-.03
        expected = (yy+zz, 0., -1./120., 0., xx+zz, 0., -1./120., 0., xx+yy)
        for actual, exact in zip(props.inertia, expected):
            self.assertAlmostEqual(actual, exact, delta=1e-11)

    def test_analytic_torus_sector(self):
        radius, tube, angle = 4., 1., 1.37
        for sweep in [angle, 2.*math.pi]:
            body = BRepPrimAPI_MakeTorus(radius, tube, sweep).Shape()
            props = properties(body)
            volume = sweep*math.pi*radius*tube**2
            area = sweep*2.*math.pi*radius*tube
            if sweep < 2.*math.pi:
                area += 2.*math.pi*tube**2
            radial = radius+tube**2/(4.*radius)
            centre = (radial*math.sin(sweep)/sweep,
                      radial*(1.-math.cos(sweep))/sweep, 0.)
            self.assertAlmostEqual(props.volume, volume, delta=volume*1e-10)
            self.assertAlmostEqual(props.area, area, delta=area*1e-10)
            self.assertLess(math.dist(props.centre, centre), 1e-10)

    def test_planar_spline_trim_area(self):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
        from OCP.Geom import Geom_BezierCurve
        from OCP.GeomConvert import GeomConvert
        from OCP.collections import Array1_gp_Pnt
        # Planar parabolic segment: 0 <= y <= x^2, 0 <= x <= 1.
        poles = array([gp_Pnt(0., 0., 0.), gp_Pnt(.5, 0., 0.), gp_Pnt(1., 1., 0.)],
                      Array1_gp_Pnt)
        curve = GeomConvert.CurveToBSplineCurve_s(Geom_BezierCurve(poles))
        wire = BRepBuilderAPI_MakeWire()
        wire.Add(BRepBuilderAPI_MakeEdge(curve).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(1., 1., 0.), gp_Pnt(1., 0., 0.)).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(1., 0., 0.), gp_Pnt(0., 0., 0.)).Edge())
        cap = BRepBuilderAPI_MakeFace(wire.Wire()).Face()
        from occt_mass import needs_span_integration
        self.assertTrue(needs_span_integration(cap))
        self.assertAlmostEqual(spline_area(cap), 1./3., delta=1e-12)
        transform = gp_Trsf()
        transform.SetRotation(gp_Ax1(gp_Pnt(2., -3., 5.), gp_Dir(1., 2., 3.)), .91)
        moved = TopoDS.Face(BRepBuilderAPI_Transform(cap, transform, True).Shape())
        self.assertAlmostEqual(spline_area(moved), 1./3., delta=1e-12)

    def test_periodic_rational_surfaces_and_poles(self):
        for body, volume, area in [
            (BRepPrimAPI_MakeSphere(3.).Shape(), 36.*math.pi, 36.*math.pi),
            (BRepPrimAPI_MakeTorus(4., 1.).Shape(), 8.*math.pi**2, 16.*math.pi**2),
        ]:
            converted = BRepBuilderAPI_NurbsConvert(body, True).Shape()
            self.assertTrue(BRepCheck_Analyzer(converted).IsValid())
            result = properties(converted)
            self.assertEqual(result.method, 'spline-span')
            self.assertAlmostEqual(result.volume, volume, delta=volume*1e-9)
            self.assertAlmostEqual(result.area, area, delta=area*1e-9)
            self.assertLess(math.dist(result.centre, (0., 0., 0.)), 1e-9)

    def test_weighted_rectangle_has_its_geometric_area(self):
        rectangle = face(surface())
        old = GProp_GProps()
        BRepGProp.SurfaceProperties_s(rectangle, old, 1e-11)
        self.assertGreater(abs(old.Mass()/300.-1.), 1e-7)
        self.assertAlmostEqual(spline_area(rectangle), 300., delta=3e-8)
        self.assertAlmostEqual(spline_area(TopoDS.Face(rectangle.Reversed())), 300., delta=3e-8)

    def test_many_spans_in_either_chart_direction(self):
        for axis in ['U', 'V']:
            net = surface()
            insert = net.InsertUKnot if axis == 'U' else net.InsertVKnot
            for i in range(1, 256):
                insert(i/256., 1, 1e-12, True)
            self.assertAlmostEqual(spline_area(face(net)), 300., delta=3e-8)

    def test_trimmed_hole_and_rigid_pose(self):
        net = surface()
        hole = BRepBuilderAPI_MakeFace(net, .17, .73, .23, .81, 1e-7).Face()
        builder = BRepBuilderAPI_MakeFace(face(net))
        builder.Add(TopoDS.Wire(BRepTools.OuterWire_s(hole).Reversed()))
        cut = builder.Face()
        a, b = net.Value(.17, .23), net.Value(.73, .81)
        expected = 300.-(b.X()-a.X())*(b.Y()-a.Y())
        self.assertTrue(BRepCheck_Analyzer(cut).IsValid())
        transform = gp_Trsf()
        transform.SetRotation(gp_Ax1(gp_Pnt(2., -3., 5.), gp_Dir(1., 2., 3.)), .91)
        moved = TopoDS.Face(BRepBuilderAPI_Transform(cut, transform, True).Shape())
        for item in [cut, moved]:
            self.assertAlmostEqual(spline_area(item), expected, delta=expected*1e-10)

    def box(self, mixed=False):
        sewing = BRepBuilderAPI_Sewing(1e-7)
        for index, (origin, u, v) in enumerate([
            ((0., 0., 0.), (0., 20., 0.), (15., 0., 0.)),
            ((0., 0., 10.), (15., 0., 0.), (0., 20., 0.)),
            ((0., 0., 0.), (0., 0., 10.), (0., 20., 0.)),
            ((15., 0., 0.), (0., 20., 0.), (0., 0., 10.)),
            ((0., 0., 0.), (15., 0., 0.), (0., 0., 10.)),
            ((0., 20., 0.), (0., 0., 10.), (15., 0., 0.)),
        ]):
            if mixed and index % 2:
                polygon = BRepBuilderAPI_MakePolygon()
                for a, b in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)]:
                    polygon.Add(gp_Pnt(*[origin[k]+a*u[k]+b*v[k] for k in range(3)]))
                polygon.Close()
                sewing.Add(BRepBuilderAPI_MakeFace(polygon.Wire()).Face())
            else:
                sewing.Add(face(surface(origin, u, v)))
        sewing.Perform()
        body = BRepBuilderAPI_MakeSolid(TopoDS.Shell(sewing.SewedShape())).Solid()
        self.assertTrue(BRepLib.OrientClosedSolid_s(body))
        self.assertTrue(BRepCheck_Analyzer(body).IsValid())
        return body

    def test_mixed_surfaces_preserve_rotated_inertia(self):
        body = self.box(mixed=True)
        transform = gp_Trsf()
        transform.SetRotation(gp_Ax1(gp_Pnt(200., -300., 500.), gp_Dir(1., 2., 3.)), .91)
        moved = BRepBuilderAPI_Transform(body, transform, True).Shape()
        result = properties(moved)
        self.assertAlmostEqual(result.volume, 3000., delta=3e-7)
        self.assertAlmostEqual(result.area, 1300., delta=1.3e-7)
        centre = gp_Pnt(7.5, 10., 5.).Transformed(transform).Coord()
        self.assertLess(math.dist(result.centre, centre), 1e-8)
        diagonal = [125000., 81250., 156250.]
        for i in range(3):
            for j in range(3):
                expected = sum(transform.Value(i+1, k+1)*diagonal[k]*transform.Value(j+1, k+1)
                               for k in range(3))
                self.assertAlmostEqual(result.inertia[3*i+j], expected, delta=1.6e-4)

    def test_weighted_box_volume_centroid_and_inertia(self):
        props = properties(self.box())
        self.assertEqual(props.method, 'spline-span')
        self.assertAlmostEqual(props.volume, 3000., delta=3e-7)
        self.assertAlmostEqual(props.area, 1300., delta=1.3e-7)
        self.assertLess(math.dist(props.centre, (7.5, 10., 5.)), 1e-8)
        inertia = props.inertia
        for i, expected in enumerate([125000., 81250., 156250.], 1):
            self.assertAlmostEqual(inertia[(i-1)*4], expected, delta=expected*1e-9)


if __name__ == '__main__':
    unittest.main()
