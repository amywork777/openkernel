"""Generate complete torus trim/extend fixtures with the release Python API."""
import json
import math
from pathlib import Path
from openkernel import Sheet, Torus
out = Path(".referee/torus-windows")
out.mkdir(parents=True, exist_ok=True)
cases = []
for scale in [.01, 1.]:
    for reverse in [False, True]:
        original = Sheet.from_faces(Torus(3*scale, scale), [0]).trim((.2, 1.4), (.3, 1.2))
        if reverse:
            original = original.reversed()
        stem = f"{scale}-{int(reverse)}"
        original.export_step(out / f"{stem}-partial.step")
        original = Sheet.read(out / f"{stem}-partial.step")
        for operation in ["trim", "extend"]:
            for i, (u0, v0) in enumerate([(0., 0.), (.3, -.4), (-8., 6.)]):
                key = f"{stem}-{operation}-{i}"
                restored = getattr(original, operation)((u0, u0+math.tau), (v0, v0+math.tau))
                source_area = 12 * math.pi**2 * scale**2
                assert restored.is_valid and restored.counts == (1, 0, 0)
                assert abs(restored.area-source_area)/source_area < 1e-8
                restored.export_step(out / f"{key}-source.step")
                restored.export_xt(out / f"{key}-source.x_t")
                for ext in ["step", "x_t"]:
                    readback = Sheet.read(out / f"{key}-source.{ext}")
                    assert readback.is_valid and readback.counts == (1, 0, 0)
                    assert abs(readback.area-source_area)/source_area < 1e-8
                distance = .05 * scale
                natural = distance * (-1 if reverse else 1)
                offset = restored.offset(distance)
                layer = restored.thicken(distance)
                offset.export_step(out / f"{key}-offset.step")
                layer.export_step(out / f"{key}-layer.step")
                r = scale + natural
                area = 12 * math.pi**2 * scale * r
                volume = 6 * math.pi**2 * scale * abs(r*r-scale**2)
                assert offset.is_valid and layer.is_valid
                assert abs(offset.area-area)/area < 1e-8
                assert abs(layer.volume-volume)/volume < 1e-8
                cases.append(dict(key=key, source=f"{key}-source.step",
                                  offset=f"{key}-offset.step", layer=f"{key}-layer.step",
                                  distance=distance, expected_source_area=source_area,
                                  expected_area=area, expected_volume=volume))
assert len(cases) == 24
(out / "cases.json").write_text(json.dumps(cases, indent=2)+"\n")
print("Generated 24 complete torus windows with offset and layer controls")
