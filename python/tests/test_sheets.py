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
    with pytest.raises(ValueError):
        sheet.thicken(1)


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
