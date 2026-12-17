"""Executable surface studies must produce valid, closed tessellated solids."""
from collections import Counter
from pathlib import Path
import runpy

import pytest
from openkernel import Sheet


@pytest.mark.parametrize('name', ['car_fender', 'bottle_surface', 'organic_shell'])
def test_surface_study(name, tmp_path, monkeypatch):
    examples = Path(__file__).resolve().parents[1] / 'examples'
    monkeypatch.syspath_prepend(str(examples))
    shapes = runpy.run_path(str(examples / f'{name}.py'))['build']()
    skin = shapes['skin']
    assert isinstance(skin, Sheet) and skin.is_valid
    for extension in ['step', 'x_t']:
        path = tmp_path / f'{name}.{extension}'
        (skin.export_step if extension == 'step' else skin.export_xt)(path)
        assert Sheet.read(path).is_valid
    solid = next(shape for label, shape in shapes.items() if label != 'skin')
    assert solid.is_valid() and solid.volume > 0
    vertices, faces = solid.tessellate(.1, 10)
    edges = Counter()
    orientations = Counter()
    for face in faces:
        assert len(set(face)) == 3
        for a, b in zip(face, face[1:] + face[:1]):
            key = tuple(sorted((a, b)))
            edges[key] += 1
            orientations[key] += 1 if a < b else -1
    assert vertices and edges
    assert set(edges.values()) == {2}
    assert set(orientations.values()) == {0}


def test_offset_envelope_study(tmp_path, monkeypatch):
    examples = Path(__file__).resolve().parents[1] / 'examples'
    monkeypatch.syspath_prepend(str(examples))
    shapes = runpy.run_path(str(examples / 'offset_envelopes.py'))['build']()
    for name, shape in shapes.items():
        valid = shape.is_valid if isinstance(shape, Sheet) else shape.is_valid()
        assert valid
        for extension in ['step', 'x_t']:
            path = tmp_path / f'{name}.{extension}'
            (shape.export_step if extension == 'step' else shape.export_xt)(path)
            assert path.stat().st_size > 0
        vertices, faces = shape.tessellate(.1, 10)
        edges = Counter()
        for face in faces:
            assert len(set(face)) == 3
            for a, b in zip(face, face[1:] + face[:1]):
                edges[tuple(sorted((a, b)))] += 1
        assert vertices and edges and set(edges.values()) == {2}


def test_perforated_mold_arrangement_study(tmp_path, monkeypatch):
    examples = Path(__file__).resolve().parents[1] / 'examples'
    monkeypatch.syspath_prepend(str(examples))
    shapes = runpy.run_path(str(examples / 'surfacing_arrangements.py'))['build']()
    assert shapes['perforated-dome'].certify_offset(.4) == 'certified'
    assert shapes['partitioned-dome'].counts[0] == 3
    assert shapes['lower-inspection-plane'].counts[0] == 2
    assert shapes['upper-inspection-plane'].counts[0] == 2
    assert shapes['mold-layer'].is_valid()
    for name, shape in shapes.items():
        for ext in ['step','x_t']:
            path = tmp_path / f'{name}.{ext}'
            (shape.export_step if ext == 'step' else shape.export_xt)(path)
            if isinstance(shape, Sheet):
                restored = Sheet.read(path)
                assert restored.is_valid and restored.counts == shape.counts


def test_crossing_ribbon_and_certified_panel_study(tmp_path,monkeypatch):
    examples=Path(__file__).resolve().parents[1]/'examples'
    monkeypatch.syspath_prepend(str(examples))
    shapes=runpy.run_path(str(examples/'surfacing_crossings.py'))['build']()
    assert shapes['certified-curved-panel'].certify_injective() == 'certified'
    assert shapes['partitioned-ribbon'].counts[0] == 3
    assert shapes['perforated-ribbon'].counts[0] == 3
    for shape in shapes.values():
        assert shape.is_valid
    for name,shape in shapes.items():
        for ext in ['step','x_t']:
            path=tmp_path/f'{name}.{ext}'
            (shape.export_step if ext=='step' else shape.export_xt)(path)
            restored=Sheet.read(path)
            assert restored.is_valid and restored.counts == shape.counts
