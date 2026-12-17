import pytest
from openkernel import Sheet, Plane, sew_sheets


def test_planar_operations_and_exchange(tmp_path):
    sheet = Sheet.plane((0, 2), (0, 3))
    assert sheet.is_valid
    assert sheet.counts == (1, 4, 4)
    for thickness in [-2, 2]:
        assert sheet.thicken(thickness).volume == pytest.approx(12)
    assert sheet.offset(2).is_valid
    assert sheet.trim((0, 1), (0, 1)).thicken(1).volume == pytest.approx(1)
    assert sheet.extend((-1, 3), (-1, 4)).thicken(1).volume == pytest.approx(20)
    for ext in ["step", "x_t"]:
        path = tmp_path / ("sheet." + ext)
        (sheet.export_step if ext == "step" else sheet.export_xt)(path)
        restored = Sheet.read(path)
        assert restored.is_valid
        assert restored.counts == sheet.counts
        assert restored.thicken(1).volume == pytest.approx(6)
    with pytest.raises(ValueError):
        sheet.untrim()
    with pytest.raises(ValueError):
        sheet.thicken(0)
    with pytest.raises(ValueError):
        sheet.offset(float("nan"))


def test_ruled_and_untrim(tmp_path):
    sheet = Sheet.ruled([(0,0,0),(1,0,1),(2,0,0)], [(0,3,0),(1,3,1),(2,3,0)], degree=2)
    assert sheet.is_valid
    assert sheet.untrim().counts == sheet.counts
    for ext in ["step", "x_t"]:
        path = tmp_path / ("ruled." + ext)
        (sheet.export_step if ext == "step" else sheet.export_xt)(path)
        assert Sheet.read(path).is_valid


def test_sew_cube():
    frames = [
        Plane((0,0,0),(0,1,0),(0,0,-1)),
        Plane((0,0,1),(1,0,0),(0,0,1)),
        Plane((0,0,0),(1,0,0),(0,-1,0)),
        Plane((0,1,0),(0,0,1),(0,1,0)),
        Plane((0,0,0),(0,0,1),(-1,0,0)),
        Plane((1,0,0),(0,1,0),(1,0,0)),
    ]
    sheets = [Sheet.plane(plane=p) for p in frames]
    assert sew_sheets(sheets).volume == pytest.approx(1)
    corner = sew_sheets([sheets[0], sheets[2]])
    assert isinstance(corner, Sheet)
    assert corner.counts == (2, 7, 6)
    with pytest.raises(ValueError):
        sew_sheets([])


def test_extract_faces():
    from openkernel import Box
    box = Box(2, 3, 4)
    sheet = Sheet.from_faces(box, [0])
    assert sheet.is_valid
    assert sheet.counts == (1, 4, 4)
    with pytest.raises(ValueError):
        Sheet.from_faces(box, [999])
    with pytest.raises(ValueError):
        Sheet.from_faces(box, [0, 0])


def test_step_import_units(tmp_path):
    sheet = Sheet.plane((0, 2), (0, 3))
    for unit in ["mm", "cm", "m"]:
        path = tmp_path / (unit + ".step")
        sheet.export_step(path, unit=unit)
        assert Sheet.read(path, unit=unit).thicken(1).volume == pytest.approx(6)
    with pytest.raises(ValueError):
        Sheet.read(path, unit="inch")


def test_boundary_network_and_blend(tmp_path):
    bottom=[(0,0,0),(1,0,0)]
    top=[(0,2,1),(1,2,1)]
    left=[bottom[0],top[0]]
    right=[bottom[1],top[1]]
    patches=[Sheet.boundary(bottom,right,top,left),
             Sheet.network([bottom,top],[0,1],[left,right],[0,1])]
    for curvature in [None,[(0,0,1),(0,0,1)]]:
        patches.append(Sheet.blend(bottom,top,[(0,2,0)]*2,[(0,2,0)]*2,curvature,curvature))
    for i, patch in enumerate(patches):
        assert patch.is_valid
        path=tmp_path/f"patch-{i}.step"
        patch.export_step(path)
        assert Sheet.read(path).is_valid
    with pytest.raises(ValueError):
        Sheet.blend(bottom,top,[(0,2,0)]*2,[(0,2,0)]*2,[(0,0,1)]*2,None)


def test_polygon_trim_and_curved_thicken():
    base=Sheet.plane((-5,5),(-5,5))
    trimmed=base.trim_polygon([(-3,-3),(3,-3),(3,3),(-3,3)],
                              [[(-1,-1),(-1,1),(1,1),(1,-1)]])
    assert trimmed.is_valid
    sheet=Sheet.ruled([(0,0,0),(1,0,0.2),(2,0,0)],[(0,3,0),(1,3,0.2),(2,3,0)],degree=2)
    assert sheet.offset(0.1).is_valid
    assert sheet.thicken(0.1).volume>0.5


def test_n_sided_fill():
    import math
    polygon=[(0.5+0.4*math.cos(i*math.tau/5),0.5+0.4*math.sin(i*math.tau/5)) for i in range(5)]
    positions=[]
    tangents=[]
    curvatures=[]
    point=lambda u,v:(u,v,0.2*u*u+0.3*v*v)
    for i,a in enumerate(polygon):
        b=polygon[(i+1)%5]
        nx,ny=-(b[1]-a[1]),b[0]-a[0]
        p,q=point(*a),point(*b)
        mid=point((a[0]+b[0])/2,(a[1]+b[1])/2)
        positions.append([p,tuple(2*m-(x+y)/2 for m,x,y in zip(mid,p,q)),q])
        tangents.append([(nx,ny,0.4*u*nx+0.6*v*ny) for u,v in [a,b]])
        curvatures.append([(0,0,0.4*nx*nx+0.6*ny*ny)]*2)
    assert Sheet.fill(polygon,positions,tangents,curvatures).is_valid


def test_trim_polygon_then_thicken():
    base=Sheet.plane((-5,5),(-5,5))
    sheet=base.trim_polygon([(0,0),(3,0),(3,1),(1,1),(1,3),(0,3)])
    for distance in [-2,2]:
        assert sheet.thicken(distance).volume==pytest.approx(10)


def test_partial_sewing_and_same_support_thickening():
    a=Sheet.plane((0,2),(0,1))
    b=Sheet.plane((.5,1.5),(1,2))
    sewn=sew_sheets([a,b])
    assert sewn.is_valid
    assert sewn.counts == (2,9,8)
    assert sewn.thicken(.2).volume == pytest.approx(.6)
    assert a.counts == (1,4,4)


def test_bezier_controls_and_revolved_wall(tmp_path):
    net=[[(0,0,0),(0,2,0)],[(2,0,0),(2,2,1)]]
    sheet=Sheet.bezier_surface(net,[[1,1.2],[1.3,1]])
    assert sheet.is_valid
    assert sheet.trim_polygon([(.1,.1),(.9,.1),(.8,.8),(.1,.9)]).thicken(.05).volume>0
    with pytest.raises(ValueError):
        Sheet.bezier_surface(net,[[1,1]])
    with pytest.raises(ValueError):
        Sheet.bezier_surface([net[0],net[1][:1]])
    tube=Sheet.revolve([(2,0,0),(2,0,3)])
    import math
    assert tube.thicken(.1).volume==pytest.approx(math.pi*(2.1**2-4)*3,abs=1e-6)
    vertices,faces=tube.tessellate()
    assert len(vertices)>0 and len(faces)>0
    for ext in ['step','x_t']:
        path=tmp_path/f'tube.{ext}'
        (tube.export_step if ext=='step' else tube.export_xt)(path)
        assert Sheet.read(path).is_valid


def test_rational_fill_binding_and_invalid_fields():
    polygon=[(0,0),(1,0),(1,1),(0,1)]
    numerators=[];weights=[]
    for i,a in enumerate(polygon):
        b=polygon[(i+1)%4];nx,ny=-(b[1]-a[1]),b[0]-a[0]
        numerators.append(([(u,v,0) for u,v in [a,b]],[(nx,ny,0)]*2,[(0,0,0)]*2))
        weights.append(([1+.2*u+.3*v for u,v in [a,b]],[.2*nx+.3*ny]*2,[0,0]))
    assert Sheet.rational_fill(polygon,numerators,weights).is_valid
    with pytest.raises(ValueError):
        Sheet.rational_fill(polygon,numerators,weights[:-1])
    with pytest.raises(ValueError):
        Sheet.rational_fill(polygon,numerators,[([-1,-1],[0,0],[0,0])]*4)
    with pytest.raises(ValueError):
        Sheet.rational_fill(polygon,numerators,[(w,d,None) for w,d,k in weights])


def test_g2_variable_offset_and_draft(tmp_path):
    net=[[(i/3,j/3,.1 if i==1 and j==2 else 0) for j in range(4)] for i in range(4)]
    base=Sheet.bezier_surface(net,[[1+.02*(i*4+j) for j in range(4)] for i in range(4)])
    sheets=[base.extend_g2((-.2,1.2),(-.15,1.3)),base.variable_offset([[.01,.04],[.03,.08]]),
            Sheet.draft([(0,0,0),(.3,.2,0),(.7,-.1,0),(1,0,0)],2,8)]
    for i,sheet in enumerate(sheets):
        assert sheet.is_valid
        for extension in ['step','x_t']:
            path=tmp_path/f'advanced-{i}.{extension}'
            (sheet.export_step if extension=='step' else sheet.export_xt)(path)
            assert Sheet.read(path).is_valid
    with pytest.raises(ValueError):
        base.variable_offset([[0,0],[0]])
    assert base.extend_g2((.1,1),(0,1)).is_valid
    with pytest.raises(ValueError):
        base.extend_g2((1,.1),(0,1))
    with pytest.raises(ValueError):
        Sheet.draft([(0,0,0),(1,0,0)],2,90)


def test_mitered_sheet_corner():
    from openkernel import Box
    cube=Box(1,1,1)
    # Pick adjacent faces by trying pairs; unsupported disconnected selections
    # are excluded before the thickening assertion.
    candidates=[]
    for i in range(6):
        for j in range(i+1,6):
            try:
                skin=Sheet.from_faces(cube,[i,j])
                if skin.counts[1]==7:
                    candidates.append(skin)
            except ValueError:
                pass
    assert len(candidates)==12
    for skin in candidates:
        assert skin.thicken(.1).is_valid()


def test_tolerant_partial_sewing_and_exchange(tmp_path):
    a=Sheet.plane((0,2),(0,1)).with_tolerance(1e-5)
    b=Sheet.plane((.5,1.5),(1,2),Plane((0,0,2e-6),(1,0,0),(0,0,1)))
    sewn=sew_sheets([a,b])
    assert sewn.is_valid and sewn.counts==(2,9,8)
    for shape in [a,sewn]:
        for extension in ['step','x_t']:
            path=tmp_path/f'tolerant.{extension}'
            (shape.export_step if extension=='step' else shape.export_xt)(path)
            for unit in ['mm','cm','m']:
                assert Sheet.read(path,unit=unit).is_valid
    with pytest.raises(ValueError):
        a.with_tolerance(1e-6)


def test_tolerant_sewing_closed_solid_exports(tmp_path):
    from openkernel import Box
    cube=Box(1,1,1)
    solid=sew_sheets([Sheet.from_faces(cube,[i]).with_tolerance(1e-5) for i in range(6)])
    assert solid.is_valid()
    assert abs(solid.volume-1)<1e-8
    for extension in ['step','x_t']:
        path=tmp_path/f'tolerant-cube.{extension}'
        (solid.export_step if extension=='step' else solid.export_xt)(path)
        assert path.stat().st_size>0


def test_global_intersection_report_and_checked_thickening():
    crossing=Sheet.bezier_surface([[(x,y,0),(x,y,.3)] for x,y in [(-1,0),(2,2),(-2,2),(1,0)]])
    report=crossing.self_intersections(.002)
    assert report['intersections']
    assert report['triangles']>0 and not report['continuous_certificate']
    with pytest.raises(ValueError):
        crossing.thicken(.01,check_chord=.002)
    solid=Sheet.plane((0,1),(0,1)).thicken(.1,check_chord=.01)
    assert not solid.self_intersections(.01)['intersections']


def test_sheet_bridges_and_tolerant_miters_exchange(tmp_path):
    from openkernel import Box,fillet_sheets,blend_sheets
    a=Sheet.plane((-2,0),(0,3))
    b=Sheet.plane((.5,2.5),(-2,0),Plane((0,0,0),(0,1,0),(1,0,0)))
    fillet=fillet_sheets(a,b,.2)
    first=Sheet.bezier_surface([[(i/3,-1+j/3,.02*(i*i+j*j)) for j in range(4)] for i in range(4)])
    second=Sheet.bezier_surface([[(i/3,1+j/3,.4+.02*(i*i+j*j)) for j in range(4)] for i in range(4)])
    bridge=blend_sheets(first,2,second,0,length=1,continuity=2)
    assert bridge.thicken(.01).is_valid()
    for name,shape in [('fillet',fillet),('bridge',bridge)]:
        assert shape.is_valid
        assert not shape.self_intersections(.01)['intersections']
        for suffix in ['step','x_t']:
            path=tmp_path/f'{name}.{suffix}'
            (shape.export_step if suffix=='step' else shape.export_xt)(path)
            assert Sheet.read(path).is_valid
    cube=Box(1,1,1)
    # Face 0 and face 2 are adjacent in the box primitive.
    skin=Sheet.from_faces(cube,[0,2]).with_tolerance(1e-5)
    solid=skin.thicken(.1)
    assert solid.is_valid()
    solid.export_step(tmp_path/'tolerant-miter.step')
    solid.export_xt(tmp_path/'tolerant-miter.x_t')
    with pytest.raises(ValueError):
        fillet_sheets(a,b,3)
    with pytest.raises(ValueError):
        blend_sheets(first,99,second,0)


def test_curved_sheet_ring_fillet(tmp_path):
    from openkernel import Cylinder
    skin=Sheet.from_faces(Cylinder(2,3),[1,2])
    # The first edge of the selected top face is its shared rim.
    rounded=skin.fillet(0,.2)
    assert rounded.is_valid and rounded.counts[0]==3
    assert not rounded.self_intersections(.02)['intersections']
    for suffix in ['step','x_t']:
        path=tmp_path/f'rounded-sheet.{suffix}'
        (rounded.export_step if suffix=='step' else rounded.export_xt)(path)
        assert Sheet.read(path).is_valid


def test_continuous_injectivity_certificate():
    graph = Sheet.bezier_surface([[(i, j, .02*(i*i+j*j)) for j in range(4)] for i in range(4)])
    assert graph.certify_injective() == 'certified'
    folded = Sheet.bezier_surface([[(x,y,0),(x,y,.3)] for x,y in [(-1,0),(2,2),(-2,2),(1,0)]])
    assert folded.certify_injective() == 'unresolved'


def test_continuous_multi_face_and_collection_certificates():
    base = Sheet.bezier_surface([[(i,j,.02*(i*i+j*j)) for j in range(4)] for i in range(4)])
    left, right = base.trim((0,.5),(0,1)), base.trim((.5,1),(0,1))
    from openkernel import sew_sheets
    joined = sew_sheets([left, right])
    assert joined.certify_injective() == 'certified'
    assert Sheet.certify_together([left,right]) == 'unresolved'
    far = Sheet.bezier_surface([[(i,j,10+.02*(i*i+j*j)) for j in range(4)] for i in range(4)])
    assert Sheet.certify_together([base,far]) == 'certified'
    assert Sheet.certify_together([base,base]) == 'unresolved'


def test_step_retains_seam_certificates_in_each_unit(tmp_path):
    from openkernel import sew_sheets
    base=Sheet.bezier_surface([[(i*30,j*15,(i*i+j*j)*.3) for j in range(4)] for i in range(4)])
    parts=[base.trim((a,b),(0,1)) for a,b in [(0,.25),(.25,.75),(.75,1)]]
    joined=sew_sheets(parts)
    path=tmp_path/'panels.step'
    joined.export_step(path)
    for unit in ['mm','cm','m']:
        restored=Sheet.read(path,unit=unit)
        assert restored.certify_injective()=='certified'
        assert restored.canonicalize_charts().counts==restored.counts


def test_tolerant_step_sheet_xt_preserves_fin_traces(tmp_path):
    base = Sheet.bezier_surface([[(i, j, .02*(i*i+j*j)) for j in range(4)] for i in range(4)])
    joined = sew_sheets([base.trim((0,.5),(0,1)), base.trim((.5,1),(0,1))])
    step = tmp_path/'panels.step'
    joined.export_step(step)
    tolerant = Sheet.read(step).with_tolerance(1e-5)
    xt = tmp_path/'tolerant.x_t'
    tolerant.export_xt(xt)
    restored = Sheet.read(xt)
    assert restored.is_valid
    assert restored.counts == tolerant.counts
    assert restored.certify_injective() == 'unresolved'


def test_different_support_contact_certificate():
    def panel(left):
        points=[]
        for i in range(4):
            x=i-3 if left else i
            points.append([(x,j,.02*(x*x+j*j)+.003*x*j*j) for j in range(4)])
        return Sheet.bezier_surface(points)
    a,b=panel(True),panel(False)
    assert Sheet.certify_together([a,b]) == 'unresolved'
    assert sew_sheets([a,b]).certify_injective() == 'certified'


def test_closed_radial_skin_collapse_and_hole_closure(tmp_path):
    import math
    from openkernel import Sphere, Torus
    ball = Sphere(2)
    skin = Sheet.from_faces(ball, [0])
    assert skin.thicken(-3).volume == pytest.approx(ball.volume)
    assert sew_sheets([skin]).volume == pytest.approx(ball.volume)
    torus = Sheet.from_faces(Torus(3, 1), [0])
    with pytest.raises(ValueError, match='horn pinch'):
        torus.thicken(2)
    r, R = 3.5, 3
    q = math.sqrt(r*r-R*R)
    envelope = math.pi**2*R*r*r + 4*math.pi*q**3/3 + 2*math.pi*R*R*q + 2*math.pi*R*r*r*math.asin(R/r)
    assert torus.thicken(2.5).volume == pytest.approx(envelope-2*math.pi**2*R)
    for i, sheet in enumerate([skin, torus]):
        for ext in ['step', 'x_t']:
            path = tmp_path / f'closed-{i}.{ext}'
            (sheet.export_step if ext == 'step' else sheet.export_xt)(path)
            restored = Sheet.read(path)
            assert restored.is_valid
            assert restored.thicken(-3).volume == pytest.approx(sheet.thicken(-3).volume)


def test_continuous_focal_certificate_and_native_arrangement(tmp_path):
    from openkernel import arrange_sheets
    z = [.5, -.5, .5]
    bowl = Sheet.bezier_surface([[(i-1,j-1,z[i]+z[j]) for j in range(3)] for i in range(3)])
    assert bowl.certify_offset(.2) == 'certified'
    assert bowl.certify_offset(1) == 'unresolved'
    with pytest.raises(ValueError):
        bowl.certify_offset(float('nan'))
    plane = Sheet.plane((-2,2),(-2,2),Plane((0,0,.2)))
    split = arrange_sheets([bowl,plane])
    assert len(split) == 2 and all(s.is_valid and s.counts[0] == 2 for s in split)
    assert bowl.imprint(plane).counts == split[0].counts
    for i,sheet in enumerate(split):
        for ext in ['step','x_t']:
            path = tmp_path / f'arranged-{i}.{ext}'
            (sheet.export_step if ext == 'step' else sheet.export_xt)(path)
            restored = Sheet.read(path)
            assert restored.is_valid and restored.counts == sheet.counts
            assert restored.certify_offset(.2) == 'certified'
    with pytest.raises(ValueError):
        arrange_sheets([])


def test_single_chart_crossing_arrangement_retains_parameter_branches(tmp_path):
    rail=[(-1,0),(2,2),(-2,2),(1,0)]
    sheet=Sheet.bezier_surface([[(x,y,0),(x,y,1)] for x,y in rail],
                              [[1,1],[1.1,1.1],[1.1,1.1],[1,1]])
    assert sheet.certify_injective() == 'unresolved'
    arranged=sheet.arrange_self_intersections()
    assert arranged.is_valid and arranged.counts[0] == 3
    for ext in ['step','x_t']:
        path=tmp_path/f'crossing.{ext}'
        (arranged.export_step if ext=='step' else arranged.export_xt)(path)
        restored=Sheet.read(path)
        assert restored.is_valid and restored.counts == arranged.counts


@pytest.mark.parametrize("reverse", [False, True])
def test_imported_oriented_offsets_and_layers(tmp_path, reverse):
    sheet = Sheet.bezier_surface([[(i, j, .02 * (i*i+j*j)) for j in range(3)] for i in range(3)])
    if reverse:
        sheet = sheet.reversed()
    source_path = tmp_path / 'oriented-source.step'
    sheet.export_step(source_path)
    sheet = Sheet.read(source_path)
    for distance in [-.03, .03]:
        offset = sheet.offset(distance)
        layer = sheet.thicken(distance)
        assert offset.is_valid and layer.is_valid and layer.volume > 0
        expected = sheet.reversed().thicken(-distance)
        assert layer.volume == pytest.approx(expected.volume, rel=1e-7)
        for ext in ['step', 'x_t']:
            path = tmp_path / f'offset-{distance}.{ext}'
            (offset.export_step if ext == 'step' else offset.export_xt)(path)
            restored = Sheet.read(path)
            assert restored.is_valid and restored.area == pytest.approx(offset.area, rel=1e-7)
    variable = sheet.variable_offset([[.01, .02], [.03, .04]])
    assert variable.is_valid


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("reanchor", [False, True])
def test_imported_conical_offsets_and_layers(tmp_path, reverse, reanchor):
    from openkernel import Cone
    solid = Cone(2, 1, 3)
    sheet = next(s for s in [Sheet.from_faces(solid, [i]) for i in range(3)]
                 if s.counts[1] == 2)
    sheet = sheet.trim((.2, 1.4), (3, 5) if reanchor else (-1.5, -.2))
    if reverse:
        sheet = sheet.reversed()
    path = tmp_path / "cone-source.step"
    sheet.export_step(path)
    sheet = Sheet.read(path)
    # Reverse the call sign to exercise the same geometric inward offset.
    distances = [-2.5] if reanchor else [-.05, .05]
    for natural_distance in distances:
        distance = natural_distance * (-1 if reverse else 1)
        offset, layer = sheet.offset(distance), sheet.thicken(distance)
        assert offset.is_valid and layer.is_valid and layer.volume > 0
        assert layer.volume == pytest.approx(sheet.reversed().thicken(-distance).volume, rel=1e-7)
        for ext in ["step", "x_t"]:
            path = tmp_path / f"cone-offset.{ext}"
            (offset.export_step if ext == "step" else offset.export_xt)(path)
            restored = Sheet.read(path)
            assert restored.is_valid and restored.area == pytest.approx(offset.area, rel=1e-7)
    if reanchor:
        with pytest.raises(ValueError):
            sheet.offset(-4 * (-1 if reverse else 1))


@pytest.mark.parametrize("kind", ["cylinder", "cone", "torus"])
@pytest.mark.parametrize("reverse", [False, True])
def test_imported_partial_periodic_variable_offsets(tmp_path, kind, reverse):
    from openkernel import Cylinder, Cone, Torus
    solid = {"cylinder": Cylinder(2, 3), "cone": Cone(2, 1, 3),
             "torus": Torus(3, 1)}[kind]
    sheet = next(s for s in [Sheet.from_faces(solid, [i])
                            for i in range(1 if kind == "torus" else 3)]
                 if kind == "torus" or s.counts[1] == 2)
    sheet = sheet.trim((.2, 1.4), (.2, 1.2))
    if reverse:
        sheet = sheet.reversed()
    path = tmp_path / "variable-source.step"
    sheet.export_step(path)
    source = Sheet.read(path)
    for values in [[[.03, .03], [.03, .03]], [[.01, .02], [.03, .04]]]:
        offset = source.variable_offset(values, u=(.2, 1.4), v=(.2, 1.2))
        assert offset.is_valid
        for ext in ["step", "x_t"]:
            path = tmp_path / f"variable-offset.{ext}"
            (offset.export_step if ext == "step" else offset.export_xt)(path)
            restored = Sheet.read(path)
            assert restored.is_valid
            assert restored.area == pytest.approx(offset.area, rel=1e-7)


@pytest.mark.parametrize("kind", ["sphere", "torus"])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
def test_imported_closed_analytic_offsets(tmp_path, kind, reverse, extension):
    import math
    from openkernel import Sphere, Torus
    solid = Sphere(2) if kind == "sphere" else Torus(3, 1)
    source = Sheet.from_faces(solid, [0])
    if reverse:
        source = source.reversed()
    source_path = tmp_path / f"closed-source.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(source_path)
    source = Sheet.read(source_path)
    assert source.is_valid and source.counts == (1, 0, 0)
    for distance in [-.1, 0., .1]:
        shifted = source.offset(distance)
        radius_change = distance * (-1 if reverse else 1)
        area = (4 * math.pi * (2 + radius_change)**2 if kind == "sphere"
                else 4 * math.pi**2 * 3 * (1 + radius_change))
        assert shifted.is_valid and shifted.counts == source.counts
        assert shifted.area == pytest.approx(area, rel=1e-8)
        path = tmp_path / f"closed-offset-{distance}.{extension}"
        (shifted.export_step if extension == "step" else shifted.export_xt)(path)
        restored = Sheet.read(path)
        assert restored.is_valid and restored.counts == source.counts
        assert restored.area == pytest.approx(area, rel=1e-8)
        if distance:
            assert restored.thicken(-distance).volume == pytest.approx(
                source.thicken(distance).volume, rel=1e-7)
    invalid = [-2, -3] if kind == "sphere" else [-1, -2, 2, 3]
    for natural_distance in invalid:
        with pytest.raises(ValueError):
            source.offset(natural_distance * (-1 if reverse else 1))


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
def test_imported_complete_torus_windows(tmp_path, reverse, extension, operation):
    import math
    from openkernel import Torus
    source = Sheet.from_faces(Torus(3, 1), [0]).trim((.2, 1.4), (.3, 1.2))
    if reverse:
        source = source.reversed()
    path = tmp_path / f"partial-torus.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for u0, v0 in [(0., 0.), (.3, -.4), (-8., 6.)]:
        restored = getattr(source, operation)((u0, u0+math.tau), (v0, v0+math.tau))
        assert restored.is_valid and restored.counts == (1, 0, 0)
        assert restored.area == pytest.approx(12 * math.pi**2, rel=1e-8)
        (restored.export_step if extension == "step" else restored.export_xt)(path)
        readback = Sheet.read(path)
        assert readback.is_valid and readback.counts == (1, 0, 0)
        assert readback.area == pytest.approx(restored.area, rel=1e-8)
        change = .05 * (-1 if reverse else 1)
        assert readback.offset(.05).area == pytest.approx(12*math.pi**2*(1+change), rel=1e-8)
    for u, v in [((0., 7.), (0., math.tau)), ((0., math.tau), (0., 7.))]:
        with pytest.raises(ValueError):
            getattr(source, operation)(u, v)


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
def test_imported_spherical_polar_windows(tmp_path, reverse, extension, operation):
    import math
    from openkernel import Sphere
    source = Sheet.from_faces(Sphere(2), [0]).trim((.2, 1.4), (-.3, .4))
    if reverse:
        source = source.reversed()
    path = tmp_path / f"polar.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for v, edges in [
        ((-math.pi/2, math.pi/2), 0),
        ((.2, math.pi/2), 1),
        ((-math.pi/2, -.2), 1),
    ]:
        restored = getattr(source, operation)((-8., -8.+math.tau), v)
        factor = 2*math.pi*(math.sin(v[1])-math.sin(v[0]))
        assert restored.is_valid and restored.counts == (1, edges, 0)
        assert restored.area == pytest.approx(4*factor, rel=1e-8)
        (restored.export_step if extension == "step" else restored.export_xt)(path)
        readback = Sheet.read(path)
        assert readback.is_valid and readback.counts == (1, edges, 0)
        assert readback.area == pytest.approx(4*factor, rel=1e-8)
        r = 2 + .05*(-1 if reverse else 1)
        assert readback.offset(.05).area == pytest.approx(factor*r*r, rel=1e-8)
        layer = readback.thicken(.05)
        assert layer.is_valid
        assert layer.volume == pytest.approx(factor*abs(r**3-8)/3, rel=1e-7)
    for v in [(-math.pi/2-.01, math.pi/2), (-math.pi/2, math.pi/2+.01)]:
        with pytest.raises(ValueError):
            getattr(source, operation)((0., math.tau), v)


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
@pytest.mark.parametrize("scale", [.01, 1.])
def test_imported_sphere_meridian_layers(tmp_path, reverse, extension, operation, scale):
    import math
    from openkernel import Sphere
    radius = 2 * scale
    source = Sheet.from_faces(Sphere(radius), [0]).trim((.2, 1.4), (-.3, .4))
    if reverse:
        source = source.reversed()
    path = tmp_path / f"meridian.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for u0, span in [(.3, 1.1), (-8., 2.1)]:
        for v in [(-1.1, -.2), (.2, 1.1), (-1.5, 1.5), (-.3, .4)]:
            restored = getattr(source, operation)((u0, u0+span), v)
            factor = span * (math.sin(v[1]) - math.sin(v[0]))
            assert restored.is_valid and restored.counts == (1, 4, 4)
            assert restored.area == pytest.approx(factor*radius**2, rel=1e-8, abs=0)
            (restored.export_step if extension == "step" else restored.export_xt)(path)
            readback = Sheet.read(path)
            assert readback.is_valid and readback.counts == restored.counts
            assert readback.area == pytest.approx(restored.area, rel=1e-8, abs=0)
            for sign in [-1., 1.]:
                distance = sign * .05 * scale
                r = radius + distance * (-1 if reverse else 1)
                assert readback.offset(distance).area == pytest.approx(factor*r*r, rel=1e-8, abs=0)
                layer = readback.thicken(distance)
                assert layer.is_valid
                assert layer.volume == pytest.approx(factor*abs(r**3-radius**3)/3, rel=1e-7, abs=0)


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
def test_imported_translated_spherical_windows(tmp_path, reverse, extension, operation):
    import math
    from openkernel import Sphere
    for centre in [(200., -300., 400.), (2000., -3000., 4000.), (-2000., 3000., -4000.)]:
        source = Sheet.from_faces(Sphere(200).moved(centre), [0])
        if reverse:
            source = source.reversed()
        path = tmp_path / f"translated.{extension}"
        (source.export_step if extension == "step" else source.export_xt)(path)
        source = Sheet.read(path)
        for v in [(-1.1, -.2), (.2, 1.1)]:
            restored = getattr(source, operation)((-8., -5.9), v)
            factor = 2.1 * (math.sin(v[1])-math.sin(v[0]))
            assert restored.is_valid and restored.counts == (1, 4, 4)
            assert restored.area == pytest.approx(factor*200**2, rel=1e-8, abs=0)
            (restored.export_step if extension == "step" else restored.export_xt)(path)
            readback = Sheet.read(path)
            assert readback.is_valid
            assert readback.area == pytest.approx(restored.area, rel=1e-8, abs=0)
            for distance in [-5., 5.]:
                r = 200 + distance * (-1 if reverse else 1)
                assert readback.offset(distance).area == pytest.approx(factor*r*r, rel=1e-8, abs=0)
                layer = readback.thicken(distance)
                assert layer.is_valid
                assert layer.volume == pytest.approx(factor*abs(r**3-200**3)/3, rel=1e-7, abs=0)


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
@pytest.mark.parametrize("scale", [.01, 1.])
def test_imported_sphere_exact_pole_layers(tmp_path, reverse, extension, operation, scale):
    import math
    from openkernel import Sphere
    radius = 2 * scale
    source = Sheet.from_faces(Sphere(radius), [0]).trim((.2, 1.4), (-.3, .4))
    if reverse:
        source = source.reversed()
    path = tmp_path / f"meridian.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for u0, span in [(.3, 1.1), (-8., 2.1), (1.1822563430549629, 5.73744047161438)]:
        for v in [(-math.pi/2, .4), (.2, math.pi/2), (-math.pi/2, math.pi/2), (-1.5, 1.5)]:
            restored = getattr(source, operation)((u0, u0+span), v)
            factor = span * (math.sin(v[1]) - math.sin(v[0]))
            assert restored.is_valid and restored.counts == (1, 4, 4)
            assert restored.area == pytest.approx(factor*radius**2, rel=1e-8, abs=0)
            (restored.export_step if extension == "step" else restored.export_xt)(path)
            readback = Sheet.read(path)
            assert readback.is_valid and readback.counts == restored.counts
            assert readback.area == pytest.approx(restored.area, rel=1e-8, abs=0)
            for sign in [-1., 1.]:
                distance = sign * .05 * scale
                r = radius + distance * (-1 if reverse else 1)
                assert readback.offset(distance).area == pytest.approx(factor*r*r, rel=1e-8, abs=0)
                layer = readback.thicken(distance)
                assert layer.is_valid
                assert layer.volume == pytest.approx(factor*abs(r**3-radius**3)/3, rel=1e-7, abs=0)



@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
@pytest.mark.parametrize("scale", [.01, 1.])
def test_imported_torus_rim_layers(tmp_path, reverse, extension, operation, scale):
    import math
    from openkernel import Torus
    source = Sheet.from_faces(Torus(3*scale, scale), [0])
    if reverse:
        source = source.reversed()
    path = tmp_path / f"torus.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for u, v in [
        ((.2, 1.4), (.3, 1.2)),
        ((-8., -8.+math.tau), (-.7, .8)),
        ((.3, 1.8), (-8., -8.+math.tau)),
    ]:
        sheet = getattr(source, operation)(u, v)
        (sheet.export_step if extension == "step" else sheet.export_xt)(path)
        sheet = Sheet.read(path)
        radius, major = scale, 3*scale
        du, dv = u[1]-u[0], v[1]-v[0]
        ds = math.sin(v[1])-math.sin(v[0])
        assert sheet.is_valid
        assert sheet.area == pytest.approx(du*radius*(major*dv+radius*ds), rel=1e-8, abs=0)
        for sign in [-1., 1.]:
            distance = sign*.05*scale
            r = radius+distance*(-1 if reverse else 1)
            volume = du*abs(major*dv*(r*r-radius*radius)/2+ds*(r**3-radius**3)/3)
            layer = sheet.thicken(distance)
            assert layer.is_valid
            assert layer.volume == pytest.approx(volume, rel=1e-7, abs=0)

@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
@pytest.mark.parametrize("scale", [.01, 1.])
def test_imported_cylinder_rim_layers(tmp_path, reverse, extension, operation, scale):
    import math
    from openkernel import Cylinder
    source = Sheet.from_faces(Cylinder(scale, 3*scale), [2])
    if reverse:
        source = source.reversed()
    path = tmp_path / f"cylinder.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for u, v in [
        ((.2, 1.4), (.3*scale, 1.2*scale)),
        ((-8., -8.+math.tau), (-.7*scale, .8*scale)),
        ((.3, 5.8), (2.*scale, 3.5*scale)),
    ]:
        sheet = getattr(source, operation)(u, v)
        (sheet.export_step if extension == "step" else sheet.export_xt)(path)
        sheet = Sheet.read(path)
        radius = scale
        du, dv = u[1]-u[0], v[1]-v[0]
        assert sheet.is_valid
        assert sheet.area == pytest.approx(du*radius*dv, rel=1e-8, abs=0)
        for sign in [-1., 1.]:
            distance = sign*.05*scale
            r = radius+distance*(-1 if reverse else 1)
            volume = du*dv*abs(r*r-radius*radius)/2
            layer = sheet.thicken(distance)
            assert layer.is_valid
            assert layer.volume == pytest.approx(volume, rel=1e-7, abs=0)

@pytest.mark.parametrize("kind", ["sphere", "torus"])
@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
def test_imported_closed_constant_fields(tmp_path, kind, scale, reverse, extension):
    import math
    from openkernel import Sphere, Torus
    radius = (2 if kind == "sphere" else 1)*scale
    solid = Sphere(radius) if kind == "sphere" else Torus(3*scale, radius)
    source = Sheet.from_faces(solid, [0])
    if reverse:
        source = source.reversed()
    path = tmp_path / f"closed-field.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    u = (-8., -8.+math.tau)
    v = (-math.pi/2, math.pi/2) if kind == "sphere" else (.3, .3+math.tau)
    for distance in [-.05*scale, 0., .05*scale]:
        r = radius + distance*(-1 if reverse else 1)
        area = 4*math.pi*r*r if kind == "sphere" else 4*math.pi**2*3*scale*r
        offset = source.variable_offset([[distance]*2]*2, u=u, v=v)
        assert offset.is_valid and offset.counts == (1, 0, 0)
        assert offset.area == pytest.approx(area, rel=1e-8, abs=0)
        (offset.export_step if extension == "step" else offset.export_xt)(path)
        readback = Sheet.read(path)
        assert readback.is_valid and readback.counts == (1, 0, 0)
        assert readback.area == pytest.approx(area, rel=1e-8, abs=0)
    with pytest.raises(ValueError):
        source.variable_offset([[.01]*2]*2, u=(.2, 1.2), v=v)
    collapse = (-3 if kind == "sphere" else 3)*scale*(-1 if reverse else 1)
    with pytest.raises(ValueError):
        source.variable_offset([[collapse]*2]*2, u=u, v=v)

@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend"])
def test_imported_polar_constant_fields(tmp_path, scale, reverse, extension, operation):
    import math
    from openkernel import Sphere
    original = Sheet.from_faces(Sphere(2*scale), [0])
    if reverse:
        original = original.reversed()
    path = tmp_path / f"polar-field.{extension}"
    for u, v in [
        ((.3, 1.4), (-math.pi/2, .4)),
        ((-8., -5.9), (.2, math.pi/2)),
        ((1.1822563430549629, 6.919696814669343), (-math.pi/2, math.pi/2)),
        ((-8., -8.+math.tau), (-math.pi/2, .4)),
        ((.3, 1.4), (-1.5, 1.5)),
    ]:
        source = getattr(original, operation)(u, v)
        (source.export_step if extension == "step" else source.export_xt)(path)
        source = Sheet.read(path)
        factor = (u[1]-u[0])*(math.sin(v[1])-math.sin(v[0]))
        for distance in [-.05*scale, 0., .05*scale]:
            r = 2*scale + distance*(-1 if reverse else 1)
            offset = source.variable_offset([[distance]*2]*2, u=u, v=v)
            assert offset.is_valid and offset.counts == source.counts
            assert offset.area == pytest.approx(factor*r*r, rel=1e-8, abs=0)
            (offset.export_step if extension == "step" else offset.export_xt)(path)
            readback = Sheet.read(path)
            assert readback.is_valid and readback.counts == source.counts
            assert readback.area == pytest.approx(factor*r*r, rel=1e-8, abs=0)
        with pytest.raises(ValueError):
            source.variable_offset([[.01]*2]*2, u=(u[0], sum(u)/2), v=v)


@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("mode", ["u", "v", "both"])
def test_imported_closed_nonconstant_torus_fields(tmp_path, scale, reverse, extension, mode):
    import math
    from openkernel import Torus
    source = Sheet.from_faces(Torus(3*scale, scale), [0])
    if reverse:
        source = source.reversed()
    path = tmp_path / f"closed-variable-field.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    u, v = (-8., -8.+math.tau), (.2, .2+math.tau)
    nu, nv = (2 if mode == "v" else 5), (2 if mode == "u" else 5)
    values = [[scale*(.01+.06*int((mode == "v" or i == 2) and (mode == "u" or j == 2)))
               for j in range(nv)] for i in range(nu)]
    offset = source.variable_offset(values, u=u, v=v)
    assert offset.is_valid and offset.counts == (1, 0, 0)
    assert offset.area > 0
    (offset.export_step if extension == "step" else offset.export_xt)(path)
    readback = Sheet.read(path)
    assert readback.is_valid and readback.counts == offset.counts
    assert readback.area == pytest.approx(offset.area, rel=1e-7, abs=0)
    with pytest.raises(ValueError):
        source.variable_offset(values, u=(0., 1.), v=v)
    with pytest.raises(ValueError):
        source.variable_offset(values, u=u, v=(0., 1.))
    with pytest.raises(ValueError):
        source.variable_offset([[(x-2*scale)*(-1 if reverse else 1) for x in row] for row in values], u=u, v=v)
    with pytest.raises(ValueError):
        source.variable_offset([[.01*scale]*2, [.08*scale]*2], u=u, v=v)


@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("mode", ["u", "v", "both"])
def test_closed_fitted_normal_offsets_and_layers(tmp_path, scale, reverse, extension, mode):
    import math
    from openkernel import Torus
    source = Sheet.from_faces(Torus(3*scale, scale), [0])
    if reverse:
        source = source.reversed()
    u, v = (-8., -8.+math.tau), (.2, .2+math.tau)
    nu, nv = (2 if mode == "v" else 5), (2 if mode == "u" else 5)
    values = [[scale*(.01+.06*int((mode == "v" or i == 2) and (mode == "u" or j == 2)))
               for j in range(nv)] for i in range(nu)]
    fitted = source.variable_offset(values, u=u, v=v)
    path = tmp_path / f"fitted-source.{extension}"
    (fitted.export_step if extension == "step" else fitted.export_xt)(path)
    fitted = Sheet.read(path)
    original_area = fitted.area
    for distance in [-.02*scale, .02*scale]:
        shifted = fitted.offset(distance)
        assert shifted.is_valid and shifted.counts == (1, 0, 0)
        (shifted.export_step if extension == "step" else shifted.export_xt)(path)
        restored = Sheet.read(path)
        assert restored.is_valid and restored.counts == shifted.counts
        assert restored.area == pytest.approx(shifted.area, rel=1e-7, abs=0)
        layer = fitted.thicken(distance)
        assert layer.is_valid and layer.volume > 0
        layer.export_step(tmp_path / "fitted-layer.step")
        layer.export_xt(tmp_path / "fitted-layer.x_t")
    assert fitted.area == original_area
    with pytest.raises(ValueError):
        fitted.offset(-2*scale*(-1 if reverse else 1))


@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("operation", ["trim", "extend", "untrim"])
def test_closed_fitted_support_windows(tmp_path, scale, reverse, extension, operation):
    import math
    from openkernel import Torus
    source = Sheet.from_faces(Torus(3*scale, scale), [0])
    if reverse:
        source = source.reversed()
    u, v = (-8., -8.+math.tau), (.2, .2+math.tau)
    values = [[scale*(.01+.06*int(i == 2 and j == 2)) for j in range(5)]
              for i in range(5)]
    fitted = source.variable_offset(values, u=u, v=v)
    original_area = fitted.area
    path = tmp_path / f"closed-fitted-window.{extension}"
    (fitted.export_step if extension == "step" else fitted.export_xt)(path)
    fitted = Sheet.read(path)
    if operation == "trim":
        result = fitted.trim((u[0]+math.tau, u[1]+math.tau), v)
    else:
        partial = fitted.trim((u[0]+.5, u[1]-.5), (v[0]+.4, v[1]-.4))
        assert partial.is_valid and partial.area < original_area
        (partial.export_step if extension == "step" else partial.export_xt)(path)
        partial = Sheet.read(path)
        result = partial.untrim() if operation == "untrim" else partial.extend(u, v)
    assert result.is_valid and result.counts == (1, 0, 0)
    assert result.area == pytest.approx(original_area, rel=1e-7, abs=0)
    (result.export_step if extension == "step" else result.export_xt)(path)
    readback = Sheet.read(path)
    assert readback.is_valid and readback.counts == (1, 0, 0)
    assert readback.area == pytest.approx(original_area, rel=1e-7, abs=0)
    assert fitted.area == pytest.approx(original_area, rel=1e-7, abs=0)
    with pytest.raises(ValueError):
        fitted.trim((u[0], u[1]+.1), v)
    with pytest.raises(ValueError):
        fitted.trim(u, (v[0], v[1]+.1))


@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("extension", ["step", "x_t"])
@pytest.mark.parametrize("periodic", ["u", "v"])
def test_g2_extension_along_open_periodic_support_direction(tmp_path, scale, reverse, extension, periodic):
    import math
    from openkernel import Cylinder, Torus
    if periodic == "u":
        solid = Cylinder(scale, 3*scale)
        skin = next(s for s in [Sheet.from_faces(solid, [i]) for i in range(3)]
                    if s.counts[1] == 2)
        u, v = (-.3, -.3+math.tau), (.2, .8)
    else:
        skin = Sheet.from_faces(Torus(3*scale, scale), [0])
        u, v = (.2, 1.2), (-.3, -.3+math.tau)
    source = skin.trim(u, v).variable_offset([[.02*scale]*2]*2, u=u, v=v)
    if reverse:
        source = source.reversed()
    original_area = source.area
    path = tmp_path / f"periodic-g2.{extension}"
    (source.export_step if extension == "step" else source.export_xt)(path)
    source = Sheet.read(path)
    for side in ["low", "high", "both"]:
        grow = lambda w: (w[0]-(.05 if side != "high" else 0),
                          w[1]+(.05 if side != "low" else 0))
        to_u, to_v = (u, grow(v)) if periodic == "u" else (grow(u), v)
        result = source.extend_g2(to_u, to_v)
        assert result.is_valid and result.counts == (1, 2, 0)
        assert result.area > original_area
        (result.export_step if extension == "step" else result.export_xt)(path)
        readback = Sheet.read(path)
        assert readback.is_valid and readback.counts == result.counts
        assert readback.area == pytest.approx(result.area, rel=1e-7, abs=0)
    with pytest.raises(ValueError):
        source.extend_g2((u[0]-.1, u[1]), v) if periodic == "u" else source.extend_g2(u, (v[0]-.1, v[1]))
    assert source.area == pytest.approx(original_area, rel=1e-7, abs=0)


@pytest.mark.parametrize("scale", [.01, 1.])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("kind", ["ruled", "cylinder"])
@pytest.mark.parametrize("window", [(.2, .8), (0., .6), (.4, 1.)])
def test_imported_fitted_field_subwindows(tmp_path, scale, reverse, kind, window):
    import math
    from openkernel import Cylinder
    if kind == "ruled":
        a = [(0,0,0), (.2,0,.1), (.5,0,-.1), (.8,0,.2), (1,0,0)]
        b = [(x,1,z) for x,_,z in a]
        source = Sheet.ruled(
            [tuple(x*scale for x in p) for p in a],
            [tuple(x*scale for x in p) for p in b], degree=3)
        u, v = (0., 1.), (0., 1.)
    else:
        solid = Cylinder(scale, 3*scale)
        skin = next(s for s in [Sheet.from_faces(solid, [i]) for i in range(3)] if s.counts[1] == 2)
        u, v = (0., math.tau), (.2, .8)
        source = skin.trim(u, v).variable_offset([[.02*scale]*2]*2, u=u, v=v)
    if reverse:
        source = source.reversed()
    uu = tuple(u[0]+(u[1]-u[0])*t for t in window)
    vv = tuple(v[0]+(v[1]-v[0])*t for t in window)
    source = source.trim(uu, vv)
    path = tmp_path/"source.step"
    source.export_step(path)
    source = Sheet.read(path)
    before = source.area
    values = [[.01*scale, .02*scale], [.03*scale, .04*scale]]
    result = source.variable_offset(values, u=uu, v=vv)
    assert result.is_valid and result.counts == (1, 4, 4)
    for ext in ["step", "x_t"]:
        path = tmp_path/("result."+ext)
        getattr(result, "export_"+("xt" if ext == "x_t" else "step"))(path)
        restored = Sheet.read(path)
        assert restored.is_valid and restored.counts == result.counts
        assert restored.area == pytest.approx(result.area, rel=1e-7)
    with pytest.raises(ValueError):
        source.variable_offset(values, u=(uu[0]+.01, uu[1]-.01), v=vv)
    assert source.area == before
