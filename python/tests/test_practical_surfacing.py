from pathlib import Path
import math
import pytest
from openkernel import Sheet, Box


def test_practical_examples_and_imported_support_edits(tmp_path, monkeypatch):
    monkeypatch.syspath_prepend(str(Path(__file__).parents[1]/'examples'))
    from practical_surfacing import build
    shapes=build(tmp_path)
    assert len(shapes)==6
    for name,sheet in shapes.items():
        assert sheet.is_valid and sheet.area>0
        assert sheet.tessellate(.08,8)[1]
        for ext in ['step','x_t']:
            path=tmp_path/f'{name}.{ext}'
            (sheet.export_step if ext=='step' else sheet.export_xt)(path)
            restored=Sheet.read(path)
            assert restored.is_valid and restored.counts==sheet.counts
            assert restored.area==pytest.approx(sheet.area,rel=1e-7)
            assert restored.tessellate(.08,8)[1]
    for ext in ['step','x_t']:
        path=tmp_path/f'solid.{ext}'
        box=Box(2,3,4)
        (box.export_step if ext=='step' else box.export_xt)(path)
        face=Sheet.read_faces(path,[0]).reversed()
        assert face.is_valid and face.trim((0,.5),(0,.5)).is_valid
        assert Sheet.from_faces(face,[0]).is_valid
        with pytest.raises(ValueError): Sheet.read_faces(path,[999])


def test_laws_and_guide_binding_controls():
    section=[(-1,0),(0,1),(1,0)]
    sheet=Sheet.sweep(section,[(0,0,0),(0,0,5)],twist=[0,180],scale=[1,2],weights=[1,.7,1])
    point=sheet.surface_point(1,.5)
    assert point==pytest.approx((0,1.5,2.5),abs=1e-6)
    assert sheet.parameter_domain==([0,1],[0,1])
    with pytest.raises(ValueError): Sheet.sweep(section,[(0,0,0),(0,0,5)],scale=[1,0])
    with pytest.raises(ValueError): Sheet.loft([section,section],guides=[section],guide_parameters=[])
    with pytest.raises(ValueError): Sheet.fill_adjacent([])
    assert math.isfinite(sheet.area)
