"""Generate full-longitude spherical polar windows and signed layer controls."""
import json
import math
from pathlib import Path
from openkernel import Sheet, Sphere
out = Path(".referee/sphere-polar-windows")
out.mkdir(parents=True, exist_ok=True)
cases = []
for scale in [.01, 1.]:
    for reverse in [False, True]:
        original = Sheet.from_faces(Sphere(2*scale), [0]).trim((.2, 1.4), (-.3, .4))
        if reverse:
            original = original.reversed()
        stem = f"{scale}-{int(reverse)}"
        original.export_step(out / f"{stem}-partial.step")
        original = Sheet.read(out / f"{stem}-partial.step")
        for operation, u0 in [("trim", .3), ("extend", -8.)]:
            for i, (v, edges) in enumerate([
                ((-math.pi/2, math.pi/2), 0),
                ((.2, math.pi/2), 1),
                ((-math.pi/2, -.2), 1),
            ]):
                key = f"{stem}-{operation}-{i}"
                restored = getattr(original, operation)((u0, u0+math.tau), v)
                factor = 2 * math.pi * (math.sin(v[1])-math.sin(v[0]))
                radius = 2*scale
                source_area = factor * radius**2
                assert restored.is_valid and restored.counts == (1, edges, 0)
                assert abs(restored.area-source_area)/source_area < 1e-8
                restored.export_step(out / f"{key}-source.step")
                restored.export_xt(out / f"{key}-source.x_t")
                for ext in ["step", "x_t"]:
                    readback = Sheet.read(out / f"{key}-source.{ext}")
                    assert readback.is_valid and readback.counts == (1, edges, 0)
                    assert abs(readback.area-source_area)/source_area < 1e-8
                distance = .05 * scale * (-1 if operation == "extend" else 1)
                natural = distance * (-1 if reverse else 1)
                offset = restored.offset(distance)
                layer = restored.thicken(distance)
                offset.export_step(out / f"{key}-offset.step")
                layer.export_step(out / f"{key}-layer.step")
                r = radius + natural
                area = factor * r**2
                volume = factor * abs(r**3-radius**3) / 3
                assert offset.is_valid and layer.is_valid
                assert abs(offset.area-area)/area < 1e-8
                assert abs(layer.volume-volume)/volume < 1e-7
                cases.append(dict(key=key, source=f"{key}-source.step",
                                  offset=f"{key}-offset.step", layer=f"{key}-layer.step",
                                  distance=distance, expected_source_area=source_area,
                                  expected_area=area, expected_volume=volume))
assert len(cases) == 24
(out / "cases.json").write_text(json.dumps(cases, indent=2)+"\n")
print("Generated 24 spherical polar windows with offsets and layer controls")
