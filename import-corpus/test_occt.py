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

    def test_open_face_has_area_but_no_enclosed_volume(self):
        plane = gp_Pln(gp_Pnt(0., 0., 30.), gp_Dir(0., 0., 1.))
        shape = BRepBuilderAPI_MakeFace(plane, 0., 10., 0., 20.).Shape()
        m = occt_probe.measure(shape)
        self.assertAlmostEqual(m['volume'], 0., places=15)
        self.assertAlmostEqual(m['area'], .0002, places=15)


if __name__ == '__main__':
    unittest.main()
