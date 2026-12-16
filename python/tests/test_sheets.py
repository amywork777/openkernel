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
