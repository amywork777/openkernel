"""Closed analytic offset fixtures generated only through the release Python API."""
import json
import math
from pathlib import Path
from openkernel import Sheet, Sphere, Torus

out = Path(".referee/closed-offsets")
out.mkdir(parents=True, exist_ok=True)
cases = []
for scale in [.01, 1.]:
    for kind in ["sphere", "torus"]:
        solid = Sphere(2 * scale) if kind == "sphere" else Torus(3 * scale, scale)
        base = Sheet.from_faces(solid, [0])
        for reverse in [False, True]:
            source = base.reversed() if reverse else base
            stem = f"{kind}-{scale}-{int(reverse)}"
            source.export_step(out / f"{stem}-source.step")
            source = Sheet.read(out / f"{stem}-source.step")
            assert source.is_valid and source.counts == (1, 0, 0)
            for d in [-.1, 0., .1]:
                distance = d * scale
                natural = distance * (-1 if reverse else 1)
                offset = source.offset(distance)
                key = f"{stem}-{d}"
                assert offset.is_valid and offset.counts == (1, 0, 0)
                r = (2 * scale if kind == "sphere" else scale) + natural
                area = 4 * math.pi * r*r if kind == "sphere" else 4 * math.pi**2 * 3 * scale * r
                assert abs(offset.area - area) / area < 1e-8
                offset.export_step(out / f"{key}-offset.step")
                offset.export_xt(out / f"{key}-offset.x_t")
                for ext in ["step", "x_t"]:
                    restored = Sheet.read(out / f"{key}-offset.{ext}")
                    assert restored.is_valid and restored.counts == (1, 0, 0)
                    assert abs(restored.area - area) / area < 1e-8
                row = dict(key=key, source=f"{stem}-source.step", offset=f"{key}-offset.step",
                           distance=distance, expected_area=area)
                if distance:
                    layer = source.thicken(distance)
                    layer.export_step(out / f"{key}-layer.step")
                    assert layer.is_valid and layer.volume > 0
                    original_r = 2 * scale if kind == "sphere" else scale
                    volume = (4 * math.pi / 3 * abs(r**3 - original_r**3)
                              if kind == "sphere" else
                              2 * math.pi**2 * 3 * scale * abs(r*r - original_r**2))
                    assert abs(layer.volume - volume) / volume < 1e-8
                    row.update(layer=f"{key}-layer.step", expected_volume=volume,
                               native_volume=layer.volume)
                cases.append(row)
assert len(cases) == 24
(out / "cases.json").write_text(json.dumps(cases, indent=2) + "\n")
print("Generated", len(cases), "closed analytic offsets and 16 layer controls")
