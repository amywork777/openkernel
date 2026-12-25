import math
import importlib.util
from pathlib import Path
import pytest
from openkernel import *

@pytest.mark.parametrize('factory,volume', [
    (lambda: Box(2, 3, 4), 24),
    (lambda: Cylinder(2, 3), 12*math.pi),
    (lambda: Sphere(2), 32*math.pi/3),
    (lambda: Cone(2, 1, 3), 7*math.pi),
    (lambda: Torus(3, 1), 6*math.pi**2),
])
def test_primitives(factory, volume):
    shape = factory()
    assert shape.is_valid()
    assert shape.volume == pytest.approx(volume, rel=1e-6)
    assert shape.area > 0


def test_operators():
    a = Box(2, 2, 2)
    b = a.moved((1, 0, 0))
    assert (a+b).volume == pytest.approx(12)
    assert (a-b).volume == pytest.approx(4)
    assert (a&b).volume == pytest.approx(4)
    assert a.volume == pytest.approx(8)


def test_builder_sketch_locations():
    with BuildPart() as part:
        with BuildSketch():
            Rectangle(10, 8)
        extrude(amount=2)
        with Locations((-2, 0, 0), (2, 0, 0)):
            Cylinder(1, 2, mode=Mode.SUBTRACT)
    assert part.part.volume == pytest.approx(160-4*math.pi)
    assert len(part.faces().filter_by(GeomType.CYLINDER)) == 2


def test_context_restoration_and_private():
    with BuildPart() as outer:
        Box(2, 2, 2)
        with pytest.raises(ValueError):
            with BuildPart():
                Box(-1, 2, 3)
        with BuildPart(mode=Mode.PRIVATE):
            Sphere(10)
        with Locations((3, 0, 0)):
            with Locations((1, 0, 0)):
                Box(1, 1, 1)
    assert outer.part.volume == pytest.approx(9)
    assert Box(1, 1, 1).center == pytest.approx((.5, .5, .5))


def test_selectors_features():
    box = Box(10, 10, 10)
    top = box.faces().sort_by(Axis.Z)[-1]
    assert top.center[2] == pytest.approx(10)
    assert len(box.edges().filter_by(Axis.Z)) == 4
    assert len(box.faces().filter_by(Axis.Z)) == 2
    assert fillet(box.edges().filter_by(Axis.Z), 1).volume < 1000
    assert chamfer(box.edges().filter_by(Axis.Z), 1).volume < 1000
    cup = shell(box, 1, [top])
    assert cup.volume == pytest.approx(424)
    side = box.faces().filter_by(Axis.X)[-1]
    assert draft([side], 3).is_valid()
    with pytest.raises(ValueError, match='another'):
        shell(Box(10, 10, 10), 1, [top])


def test_offsets():
    assert extrude(offset(Circle(2), 1), 2).volume == pytest.approx(18*math.pi)
    assert extrude(offset(Rectangle(4, 6), 1), 2).volume == pytest.approx(96)
    with pytest.raises(ValueError):
        offset(Rectangle(4, 6), -4)
    assert offset(Sphere(2), 1).volume == pytest.approx(36*math.pi)


def test_loft_revolve_sweep():
    tube = revolve(Polygon((2, 0), (3, 0), (3, 4), (2, 4), plane=Plane.XZ))
    assert tube.volume == pytest.approx(20*math.pi)
    shape = loft([Circle(2), Circle(1, plane=Plane.XY.offset(3))])
    assert shape.volume == pytest.approx(7*math.pi, rel=1e-5)
    with BuildLine() as path:
        Spline((0, 0, 0), (0, 0, 2), (0, 0, 4), (0, 0, 6))
    swept = sweep(Circle(1), path)
    assert swept.volume == pytest.approx(6*math.pi, rel=1e-5)


def test_mesh_exports(tmp_path):
    shape = Box(2, 3, 4)
    vertices, triangles = shape.tessellate()
    assert len(vertices) >= 8 and len(triangles) >= 12
    assert all(0 <= i < len(vertices) for t in triangles for i in t)
    export_step(shape, tmp_path/'box.step')
    export_xt(shape, tmp_path/'box.x_t')
    export_stl(shape, tmp_path/'box.stl')
    assert 'ISO-10303-21' in (tmp_path/'box.step').read_text()
    assert (tmp_path/'box.x_t').stat().st_size > 100
    assert 'vertex' in (tmp_path/'box.stl').read_text()
    assert shape.mass_properties().inertia[0][0] == pytest.approx(50)

@pytest.mark.parametrize('name', ['bracket', 'flange', 'gear', 'impeller', 'enclosure'])
def test_examples(name, tmp_path):
    path = Path(__file__).parents[1]/'examples'/f'{name}.py'
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    shape = module.build()
    assert shape.is_valid()
    assert shape.volume > 0
    export_step(shape, tmp_path/f'{name}.step')

@pytest.mark.parametrize('factory', [lambda: Box(0, 1, 1), lambda: Cylinder(-1, 1), lambda: Sphere(float('nan')), lambda: Torus(1, 2), lambda: Cone(0, 0, 1)])
def test_invalid_dimensions(factory):
    with pytest.raises(ValueError):
        factory()


def test_patterns_and_pending_sections():
    with BuildPart() as part:
        with GridLocations(3, 3, 2, 3):
            Box(1, 1, 1)
    assert part.part.volume == pytest.approx(6)
    with BuildPart() as lofted:
        with BuildSketch():
            Circle(2)
        with BuildSketch(Plane.XY.offset(3)):
            Circle(1)
        loft()
        assert not lofted.pending
    assert lofted.part.volume == pytest.approx(7*math.pi, rel=1e-5)


def test_section_blends():
    box = Box(20, 10, 10)
    top = box.faces().sort_by(Axis.Z)[-1]
    edge = box.edges().filter_by(lambda e: abs(e.center[0]-20) < 1e-9 and abs(e.center[2]-10) < 1e-9)
    assert len(edge) == 1
    parabola = blend(edge, top, 3, section="conic", rho=.5)
    assert parabola.is_valid()
    assert parabola.volume == pytest.approx(1985)
    assert blend(edge, top, 3, section="curvature").volume == pytest.approx(1991)
    assert blend(edge, top, 1, 3).volume == pytest.approx(2000-30*(1-math.pi/4))
    flat = blend(edge, top, 2, 3, section="bezier", points=[(1, 0), (0, 1)])
    assert flat.volume == pytest.approx(1970)
    for bad in (dict(section="conic"), dict(section="conic", rho=1.5), dict(rho=.5),
                dict(section="bezier"), dict(points=[(1, 0), (0, 1)]), dict(section="round")):
        with pytest.raises(ValueError):
            blend(edge, top, 3, **bad)
    with pytest.raises(ValueError, match='incorrect'):
        blend(edge, edge[0], 3)
    with pytest.raises(ValueError, match='another'):
        blend(edge, Box(20, 10, 10).faces().sort_by(Axis.Z)[-1], 3)


def test_radius_laws():
    box = Box(10, 10, 10)
    edge = box.edges().filter_by(lambda e: e.kind == GeomType.LINE and abs(e.center[0]-10) < 1e-9 and abs(e.center[1]-10) < 1e-9)
    assert len(edge) == 1
    quarter = 1-math.pi/4
    grown = tapered_fillet(edge, 1, 2, (10, 10, 0))
    assert grown.is_valid()
    assert grown.volume == pytest.approx(1000-70/3*quarter)
    assert tapered_fillet(edge, 2, 1, (10, 10, 10)).volume == pytest.approx(1000-70/3*quarter)
    assert tapered_fillet(edge, 2, 0, (10, 10, 0)).volume == pytest.approx(1000-40/3*quarter)
    rolled = variable_fillet(edge, 1, 2, (10, 10, 0))
    assert rolled.is_valid()
    assert 1000-4*10*quarter < rolled.volume < 1000-10*quarter
    with pytest.raises(ValueError, match='one edge'):
        tapered_fillet(box.edges().filter_by(Axis.Z), 1, 2, (0, 0, 0))


def test_eased_fillet():
    box = Box(10, 10, 10)
    edge = box.edges().filter_by(lambda e: e.kind == GeomType.LINE and abs(e.center[0]-10) < 1e-9 and abs(e.center[1]-10) < 1e-9)
    quarter = 1-math.pi/4
    eased = eased_fillet(edge, [((10, 10, 0), 1), ((10, 10, 4), 2), ((10, 10, 10), 1.5)])
    assert eased.is_valid()
    assert eased.volume == pytest.approx(1000-quarter*(4*7/3+6*9.25/3))
    with pytest.raises(ValueError, match='each end'):
        eased_fillet(edge, [((10, 10, 0), 1), ((10, 10, 4), 2)])
    with pytest.raises(ValueError, match='none of the edges'):
        eased_fillet(edge, [((10, 10, 0), 1), ((10, 9, 4), 2), ((10, 10, 10), 1)])
    with pytest.raises(ValueError, match='two radii'):
        eased_fillet(edge, [((10, 10, 0), 1), ((10, 10, 0), 2), ((10, 10, 10), 1)])
    # The rim of a pocket's floor, wider along its sides than its corners are.
    pocket = fillet(Box(50, 50, 12).edges().filter_by(Axis.Z), 4).moved((15, 15, 6))
    block = Box(80, 80, 16) - pocket
    rim = block.edges().filter_by(lambda e: abs(e.center[2]-6) < 1e-9)
    assert len(rim) == 8
    radii = []
    for a, b in ((19, 15), (61, 15), (19, 65), (61, 65)):
        radii += [((a, b, 6), 4), ((b, a, 6), 4)]
    for a, b in ((40, 15), (40, 65)):
        radii += [((a, b, 6), 6), ((b, a, 6), 6)]
    eased = eased_fillet(rim, radii)
    assert eased.is_valid()
    assert eased.volume == pytest.approx(82296-3608*math.pi/3, rel=1e-9)
    assert len(eased.faces()) == len(block.faces())+12


def test_stale_selection_rejected():
    with BuildPart() as part:
        Box(10, 10, 10)
        old = part.edges().filter_by(Axis.Z)
        fillet(old, 1)
        with pytest.raises(ValueError, match='stale'):
            chamfer(old, .2)


def test_ocp_bridge():
    pytest.importorskip('OCP')
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    shape = Box(2, 3, 4).to_ocp()
    assert BRepCheck_Analyzer(shape).IsValid()
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    assert props.Mass() == pytest.approx(24)


def test_step_units(tmp_path):
    box = Box(2, 3, 4)
    for unit, prefix in [('mm', '.MILLI.'), ('cm', '.CENTI.'), ('m', '$')]:
        path = export_step(box, tmp_path/f'box-{unit}.step', unit)
        assert f'SI_UNIT({prefix},.METRE.)' in path.read_text()
    with pytest.raises(ValueError):
        export_step(box, tmp_path/'invalid.step', 'unknown')


def test_spline_profiles_and_spatial_paths():
    closed = Spline((2, 0), (0, 2), (-2, 0), (0, -2), (2, 0))
    solid = extrude(closed, amount=2)
    assert solid.is_valid()
    assert solid.volume == pytest.approx(25.6)
    path = Spline((0, 0, 0), (0, 0, 2), (1, 0, 4), (2, 1, 6))
    swept = sweep(Circle(.25), path)
    assert swept.is_valid()
    assert swept.volume > 6*math.pi*.25**2


def test_optional_mesh_display():
    pytest.importorskip('trimesh')
    pytest.importorskip('plotly')
    shape = Box(2, 3, 4)
    mesh = shape.to_trimesh()
    assert mesh.is_watertight
    assert mesh.volume == pytest.approx(24)
    html = shape._repr_html_()
    assert 'Plotly.newPlot' in html
    assert 'mesh3d' in html


def test_stl_normals_and_precision(tmp_path):
    shape = Box(.001, .002, .003).moved((123.456789, 0, 0))
    text = export_stl(shape, tmp_path/'precise.stl', tolerance=.0001).read_text()
    normals = [tuple(map(float, line.split()[2:])) for line in text.splitlines() if line.startswith('facet normal')]
    assert all(sum(x*x for x in normal) == pytest.approx(1) for normal in normals)
    xs = [float(line.split()[1]) for line in text.splitlines() if line.startswith('vertex')]
    assert max(xs)-min(xs) == pytest.approx(.001, rel=1e-9)
