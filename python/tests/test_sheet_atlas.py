from pathlib import Path
from openkernel import Sheet


def test_nonswept_and_tangential_examples_exchange(tmp_path, monkeypatch):
    monkeypatch.syspath_prepend(str(Path(__file__).parents[1] / 'examples'))
    from surfacing_atlas import build
    shapes = build()
    assert shapes['tangential-contact-skin'].counts[0] == 3
    for name, sheet in shapes.items():
        assert sheet.is_valid and sheet.counts[0] > 1
        vertices, triangles = sheet.tessellate(.08, 8)
        assert vertices and triangles
        assert len(triangles) < 100_000
        for ext in ['step', 'x_t']:
            path = tmp_path / f'{name}.{ext}'
            (sheet.export_step if ext == 'step' else sheet.export_xt)(path)
            restored = Sheet.read(path)
            assert restored.is_valid and restored.counts == sheet.counts
            assert restored.tessellate(.08, 8)[1]
