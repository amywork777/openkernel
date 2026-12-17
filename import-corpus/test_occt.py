"""Independent analytic controls for the referee (requires optional OCP)."""
import unittest
try:
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.gp import gp_Pnt, gp_Pln, gp_Dir
    import occt_probe
    AVAILABLE = True
except ImportError:
    AVAILABLE = False


@unittest.skipUnless(AVAILABLE, 'optional OCP environment required')
class RefereeTests(unittest.TestCase):
    def test_translated_box_units_topology_and_mass(self):
        shape = BRepPrimAPI_MakeBox(gp_Pnt(5., -4., 2.), 10., 20., 30.).Shape()
        m = occt_probe.measure(shape)
        self.assertTrue(m['valid'])
        self.assertEqual([m[k] for k in ['solids', 'faces', 'edges', 'vertices']], [1, 6, 12, 8])
        self.assertAlmostEqual(m['volume'], 6e-6, places=15)
        self.assertAlmostEqual(m['area'], .0022, places=15)
        for a, b in zip(m['centre'], [.010, .006, .017]):
            self.assertAlmostEqual(a, b, places=14)

    def test_extrusion_mass_is_independent_of_profile_knot_spacing(self):
        from OCP.Geom import Geom_BSplineCurve
        from OCP.collections import Array1_gp_Pnt, Array1_double, Array1_int
        from OCP.gp import gp_Vec
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
        from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
        # One degree-one spline traces the exact perimeter of a 10x20 box.
        # Uneven parameter spans change no geometry; its height is 30 mm.
        for values in [[0., .001, .01, .9, 1.], [0., .15, .4, .65, 1.]]:
            points, knots, mult = Array1_gp_Pnt(1, 5), Array1_double(1, 5), Array1_int(1, 5)
            for i, ((x, y), u) in enumerate(zip([(0, 0), (10, 0), (10, 20), (0, 20), (0, 0)], values), 1):
                points.SetValue(i, gp_Pnt(x, y, 0.))
                knots.SetValue(i, u)
                mult.SetValue(i, 2 if i in [1, 5] else 1)
            curve = Geom_BSplineCurve(points, knots, mult, 1, False)
            wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(curve).Edge()).Wire()
            face = BRepBuilderAPI_MakeFace(wire, True).Face()
            shape = BRepPrimAPI_MakePrism(face, gp_Vec(0., 0., 30.)).Shape()
            before = occt_probe.measure(shape)
            self.assertTrue(before['valid'])
            prepared, details = occt_probe.prepare_measurement(shape)
            after = occt_probe.measure(prepared)
            self.assertTrue(details['accepted'])
            self.assertTrue(after['valid'])
            for key in ['solids', 'faces', 'edges', 'vertices']:
                self.assertEqual(before[key], after[key])
            self.assertAlmostEqual(after['volume'], 6e-6, places=15)
            self.assertAlmostEqual(after['area'], .0022, places=15)
            for a, b in zip(after['centre'], [.005, .010, .015]):
                self.assertAlmostEqual(a, b, places=14)

    def test_compound_volume_centroid_is_weighted_per_solid(self):
        from OCP.BRep import BRep_Builder
        from OCP.TopoDS import TopoDS_Compound
        builder = BRep_Builder()
        shape = TopoDS_Compound()
        builder.MakeCompound(shape)
        builder.Add(shape,BRepPrimAPI_MakeBox(10.,10.,10.).Shape())
        builder.Add(shape,BRepPrimAPI_MakeBox(gp_Pnt(100.,0.,0.),20.,10.,10.).Shape())
        m = occt_probe.measure(shape)
        self.assertAlmostEqual(m['volume'],3e-6,places=15)
        self.assertAlmostEqual(m['centre'][0],.075,places=14)

    def test_independent_definition_transfer_keeps_auxiliary_sheets(self):
        import tempfile
        from pathlib import Path
        from OCP.STEPControl import STEPControl_Writer, STEPControl_AsIs
        from OCP.IFSelect import IFSelect_RetDone
        writer = STEPControl_Writer()
        writer.Transfer(BRepPrimAPI_MakeBox(10.,20.,30.).Shape(),STEPControl_AsIs)
        for z in [50.,70.]:
            plane=gp_Pln(gp_Pnt(0.,0.,z),gp_Dir(0.,0.,1.))
            writer.Transfer(BRepBuilderAPI_MakeFace(plane,0.,10.,0.,20.).Shape(),STEPControl_AsIs)
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/'parts.step'
            self.assertEqual(writer.Write(str(path)),IFSelect_RetDone)
            shape,selection=occt_probe.read_shape(path)
            m=occt_probe.measure(shape)
            path.write_text(path.read_text().replace('ADVANCED_BREP_SHAPE_REPRESENTATION','SHAPE_REPRESENTATION'))
            generic,_=occt_probe.read_shape(path)
            self.assertAlmostEqual(occt_probe.measure(generic)['volume'],m['volume'],places=14)
            import re
            text, count = re.subn(r'UNCERTAINTY_MEASURE_WITH_UNIT\s*\(\s*LENGTH_MEASURE\([^)]*\)',
                                  'UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.001)', path.read_text())
            self.assertGreater(count, 0)
            path.write_text(text.replace('SI_UNIT(.MILLI.,.METRE.)', 'SI_UNIT(.CENTI.,.METRE.)'))
            preparation = {}
            occt_probe.read_shape(path, preparation)
            self.assertAlmostEqual(preparation['declared_connection_uncertainty_m'], 1e-5, places=14)
        self.assertIn('independent',selection)
        self.assertTrue(m['valid'])
        self.assertEqual(m['faces'],8)
        self.assertAlmostEqual(m['area'],.0026,places=14)
        self.assertAlmostEqual(m['volume'],6e-6,places=15)

    def test_independent_void_transfer_preserves_cavity_shell(self):
        import tempfile
        from pathlib import Path
        from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
        from OCP.STEPControl import STEPControl_Writer, STEPControl_AsIs
        from OCP.IFSelect import IFSelect_RetDone
        outer = BRepPrimAPI_MakeBox(10., 10., 10.).Shape()
        inner = BRepPrimAPI_MakeBox(gp_Pnt(1., 2., 3.), 2., 2., 2.).Shape()
        shape = BRepAlgoAPI_Cut(outer, inner).Shape()
        writer = STEPControl_Writer()
        writer.Transfer(shape, STEPControl_AsIs)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/'cavity.step'
            self.assertEqual(writer.Write(str(path)), IFSelect_RetDone)
            self.assertIn('BREP_WITH_VOIDS', path.read_text())
            actual, _ = occt_probe.read_shape(path)
        m = occt_probe.measure(actual)
        self.assertTrue(m['valid'])
        self.assertEqual(m['faces'], 12)
        self.assertAlmostEqual(m['volume'], 992e-9, places=15)
        self.assertAlmostEqual(m['area'], 624e-6, places=15)
        for i, c in enumerate([2., 3., 4.]):
            self.assertAlmostEqual(m['centre'][i], (5000.-8.*c)/992./1000., places=14)

    def test_rectangular_spline_quadrature_matches_analytic_cylinder_patch(self):
        import math
        from OCP.Geom import Geom_CylindricalSurface, Geom_RectangularTrimmedSurface
        from OCP.GeomConvert import GeomConvert
        from OCP.gp import gp_Ax3
        cylinder = Geom_CylindricalSurface(gp_Ax3(), 10.)
        surface = GeomConvert.SurfaceToBSplineSurface_s(
            Geom_RectangularTrimmedSurface(cylinder, 0., math.pi/2, 0., 20.))
        face = BRepBuilderAPI_MakeFace(surface, 1e-9).Face()
        rectangle = occt_probe.rectangular_spline_face(face)
        self.assertIsNotNone(rectangle)
        area, diagnostics = occt_probe.spline_rectangle_area(*rectangle)
        self.assertEqual(diagnostics['status'], 'converged')
        self.assertAlmostEqual(area, math.pi*100/1e6, places=14)
        missing, diagnostics = occt_probe.spline_rectangle_area(*rectangle, evaluation_budget=1)
        self.assertIsNone(missing)
        self.assertEqual(diagnostics['status'], 'work_limit')
        # The extra inner wire must never be replaced by its bounding rectangle.
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon
        polygon = BRepBuilderAPI_MakePolygon()
        for x, y in [(1., 1.), (1., 2.), (2., 2.), (2., 1.)]:
            polygon.Add(gp_Pnt(x, y, 0.))
        polygon.Close()
        from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
        from OCP.TopoDS import TopoDS
        maker = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(), gp_Dir(0., 0., 1.)), 0., 10., 0., 10.)
        maker.Add(polygon.Wire())
        holed = TopoDS.Face(BRepBuilderAPI_NurbsConvert(maker.Face(), True).Shape())
        self.assertTrue(occt_probe.measure(holed)['valid'])
        self.assertIsNone(occt_probe.rectangular_spline_face(holed))

    def test_solid_rectangle_refinement_preserves_other_measurements(self):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
        shape = BRepBuilderAPI_NurbsConvert(BRepPrimAPI_MakeBox(10., 20., 30.).Shape(), True).Shape()
        raw = occt_probe.measure(shape)
        refined = dict(raw)
        operations = occt_probe.refine_rectangular_areas(shape, refined)
        self.assertEqual(len(operations), 6)
        self.assertTrue(all(op['status'] == 'converged' for op in operations))
        self.assertAlmostEqual(refined['area'], .0022, places=14)
        for key in raw.keys()-{'area'}:
            self.assertEqual(raw[key], refined[key])

    def test_rectangular_spline_face_accepts_subdivided_sides_and_reversal(self):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon, BRepBuilderAPI_NurbsConvert
        from OCP.TopoDS import TopoDS
        polygon = BRepBuilderAPI_MakePolygon()
        for x, y in [(0., 0.), (4., 0.), (10., 0.), (10., 20.), (0., 20.)]:
            polygon.Add(gp_Pnt(x, y, 0.))
        polygon.Close()
        face = BRepBuilderAPI_MakeFace(polygon.Wire(), True).Face()
        face = TopoDS.Face(BRepBuilderAPI_NurbsConvert(face, True).Shape())
        self.assertTrue(occt_probe.measure(face)['valid'])
        for candidate in [face, TopoDS.Face(face.Reversed())]:
            rectangle = occt_probe.rectangular_spline_face(candidate)
            self.assertIsNotNone(rectangle)
            area, diagnostics = occt_probe.spline_rectangle_area(*rectangle)
            self.assertEqual(diagnostics['status'], 'converged')
            self.assertAlmostEqual(area, .0002, places=14)
        # A backtracking side covers the same interval more than once.
        overlap = BRepBuilderAPI_MakePolygon()
        for x, y in [(0., 0.), (10., 0.), (4., 0.), (10., 0.), (10., 20.), (0., 20.)]:
            overlap.Add(gp_Pnt(x, y, 0.))
        overlap.Close()
        malformed = BRepBuilderAPI_MakeFace(overlap.Wire(), True).Face()
        malformed = TopoDS.Face(BRepBuilderAPI_NurbsConvert(malformed, True).Shape())
        self.assertIsNone(occt_probe.rectangular_spline_face(malformed))

    def test_spline_area_resolves_an_interior_stationary_line(self):
        from OCP.Geom import Geom_BSplineSurface
        from OCP.collections import Array2_gp_Pnt as TColgp_Array2OfPnt
        from OCP.collections import Array1_double as TColStd_Array1OfReal, Array1_int as TColStd_Array1OfInteger
        knots = TColStd_Array1OfReal(1, 2)
        knots.SetValue(1, 0.)
        knots.SetValue(2, 1.)
        um, vm = TColStd_Array1OfInteger(1, 2), TColStd_Array1OfInteger(1, 2)
        for i in [1, 2]:
            um.SetValue(i, 3)
            vm.SetValue(i, 2)
        # x=(u-c)^2, y=v: area is integral |2(u-c)|, not a CAD solid.
        for c in [.5, .37]:
            poles = TColgp_Array2OfPnt(1, 3, 1, 2)
            for i, x in enumerate([c*c, c*c-c, (1-c)**2], 1):
                for j in [1, 2]:
                    poles.SetValue(i, j, gp_Pnt(x, j-1., 0.))
            surface = Geom_BSplineSurface(poles, knots, knots, um, vm, 2, 1, False, False)
            area, diagnostics = occt_probe.spline_rectangle_area(surface, (0., 1., 0., 1.))
            self.assertEqual(diagnostics['status'], 'converged')
            self.assertAlmostEqual(area, (c*c+(1-c)**2)/1e6, places=14)

    def test_gauss_rule_integrates_polynomials_and_has_unit_symmetry(self):
        for order in [12, 24, 48, 96]:
            rule = occt_probe.gauss_rule(order)
            self.assertAlmostEqual(sum(w for _, w in rule), 2., places=13)
            self.assertAlmostEqual(sum(w*x**10 for x, w in rule), 2/11, places=13)
            self.assertAlmostEqual(sum(w*x**11 for x, w in rule), 0., places=13)

    def test_periodic_spline_seam_preserves_analytic_disc_centroid(self):
        import math
        from OCP.Geom import Geom_Circle
        from OCP.GeomConvert import GeomConvert
        from OCP.gp import gp_Ax2
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
        curve = GeomConvert.CurveToBSplineCurve_s(Geom_Circle(gp_Ax2(), 10.))
        a, b = curve.FirstParameter(), curve.LastParameter()
        edge = BRepBuilderAPI_MakeEdge(curve, a+.31*(b-a), b+.31*(b-a)).Edge()
        shape = BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()
        raw = occt_probe.measure(shape)
        reference, operations = occt_probe.prepare_measurement(shape)
        measured = occt_probe.measure(reference)
        self.assertTrue(operations['accepted'])
        self.assertTrue(operations['split_periodic_seams'])
        self.assertAlmostEqual(measured['area'], math.pi*100/1e6, places=14)
        self.assertLess(math.dist(measured['centre'], [0.,0.,0.]), 1e-12)
        self.assertEqual(raw['edges'], 1)
        self.assertGreater(measured['edges'], raw['edges'])

    def test_spherical_pcurve_reprojection_keeps_original_geometry(self):
        import math
        from OCP.Geom import Geom_SphericalSurface
        from OCP.gp import gp_Ax3, gp_Vec2d
        from OCP.BRep import BRep_Tool, BRep_Builder
        from OCP.TopExp import TopExp_Explorer
        from OCP.TopAbs import TopAbs_EDGE
        from OCP.TopoDS import TopoDS
        support = Geom_SphericalSurface(gp_Ax3(), 10.)
        shape = BRepBuilderAPI_MakeFace(support, .2, 2.8, -.3, .7, 1e-9).Face()
        explorer = TopExp_Explorer(shape, TopAbs_EDGE)
        while explorer.More():
            edge = TopoDS.Edge(explorer.Current())
            if BRep_Tool.Curve_s(edge, 0., 0.).DynamicType().Name() == 'Geom_Circle':
                break
            explorer.Next()
        pc = BRep_Tool.CurveOnSurface_s(edge, shape, 0., 0.).Copy()
        pc.Translate(gp_Vec2d(0., .001))
        BRep_Builder().UpdateEdge(edge, pc, shape, .02)
        reference, operations = occt_probe.prepare_measurement(shape)
        self.assertTrue(operations['accepted'])
        self.assertEqual(len(operations['rebuilt_pcurves']), 1)
        repair = operations['rebuilt_pcurves'][0]
        self.assertGreater(repair['before_m'], 1e-6)
        self.assertLess(repair['after_m'], 1e-9)
        self.assertAlmostEqual(occt_probe.measure(reference)['area'],
                               100*2.6*(math.sin(.7)-math.sin(-.3))/1e6, places=14)

    def test_declared_uncertainty_changes_validity_without_moving_geometry(self):
        from OCP.BRep import BRep_Tool, BRep_Builder
        from OCP.BRepCheck import BRepCheck_Analyzer
        from OCP.TopExp import TopExp_Explorer
        from OCP.TopAbs import TopAbs_EDGE
        from OCP.TopoDS import TopoDS
        from OCP.gp import gp_Vec2d
        shape = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(),gp_Dir(0,0,1)), 0.,10.,0.,20.).Face()
        edge = TopoDS.Edge(TopExp_Explorer(shape, TopAbs_EDGE).Current())
        pc = BRep_Tool.CurveOnSurface_s(edge, shape, 0.,0.).Copy()
        pc.Translate(gp_Vec2d(.0005, 0.))
        BRep_Builder().UpdateEdge(edge, pc, shape, 1e-7)
        curve = BRep_Tool.Curve_s(edge,0.,0.)
        point = curve.Value(.5)
        area = occt_probe.measure(shape)['area']
        occt_probe.apply_declared_uncertainty(shape, 1e-5)
        self.assertFalse(BRepCheck_Analyzer(shape).IsValid())
        occt_probe.apply_declared_uncertainty(shape, 1e-3)
        self.assertTrue(BRepCheck_Analyzer(shape).IsValid())
        self.assertEqual(occt_probe.measure(shape)['area'], area)
        self.assertEqual(curve.Value(.5).Distance(point), 0.)

    def test_open_face_has_area_but_no_enclosed_volume(self):
        plane = gp_Pln(gp_Pnt(0., 0., 30.), gp_Dir(0., 0., 1.))
        shape = BRepBuilderAPI_MakeFace(plane, 0., 10., 0., 20.).Shape()
        m = occt_probe.measure(shape)
        self.assertAlmostEqual(m['volume'], 0., places=15)
        self.assertAlmostEqual(m['area'], .0002, places=15)


if __name__ == '__main__':
    unittest.main()
