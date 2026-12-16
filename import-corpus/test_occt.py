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
        self.assertIn('independent',selection)
        self.assertTrue(m['valid'])
        self.assertEqual(m['faces'],8)
        self.assertAlmostEqual(m['area'],.0026,places=14)
        self.assertAlmostEqual(m['volume'],6e-6,places=15)

    def test_open_face_has_area_but_no_enclosed_volume(self):
        plane = gp_Pln(gp_Pnt(0., 0., 30.), gp_Dir(0., 0., 1.))
        shape = BRepBuilderAPI_MakeFace(plane, 0., 10., 0., 20.).Shape()
        m = occt_probe.measure(shape)
        self.assertAlmostEqual(m['volume'], 0., places=15)
        self.assertAlmostEqual(m['area'], .0002, places=15)


if __name__ == '__main__':
    unittest.main()
