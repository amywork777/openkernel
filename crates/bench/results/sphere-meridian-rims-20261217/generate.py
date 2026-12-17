"""Generate partial-longitude spherical windows with meridian layer rims."""
import argparse
import json
import math
from pathlib import Path
from openkernel import Sheet, Sphere
parser = argparse.ArgumentParser()
parser.add_argument("--output", default=".referee/sphere-meridian-rims")
parser.add_argument("--record-baseline", action="store_true")
args = parser.parse_args()
out = Path(args.output)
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
        for operation, u0, span in [("trim", .3, 1.1), ("extend", -8., 2.1)]:
            for i, v in enumerate([
                (-1.1, -.2),
                (.2, 1.1),
                (-1.5, 1.5),
                (-.3, .4),
            ]):
                key = f"{stem}-{operation}-{i}"
                restored = getattr(original, operation)((u0, u0+span), v)
                factor = span * (math.sin(v[1])-math.sin(v[0]))
                radius = 2*scale
                source_area = factor * radius**2
                assert restored.is_valid and restored.counts == (1, 4, 4)
                assert abs(restored.area-source_area)/source_area < 1e-8
                restored.export_step(out / f"{key}-source.step")
                restored.export_xt(out / f"{key}-source.x_t")
                for ext in ["step", "x_t"]:
                    readback = Sheet.read(out / f"{key}-source.{ext}")
                    assert readback.is_valid and readback.counts == (1, 4, 4)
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
                native_volume_error = abs(layer.volume-volume)/volume
                if not args.record_baseline:
                    assert native_volume_error < 1e-7, (key, native_volume_error)
                cases.append(dict(key=key, source=f"{key}-source.step",
                                  offset=f"{key}-offset.step", layer=f"{key}-layer.step",
                                  distance=distance, native_relative_volume_error=native_volume_error, expected_source_area=source_area,
                                  expected_area=area, expected_volume=volume))
assert len(cases) == 32
(out / "cases.json").write_text(json.dumps(cases, indent=2)+"\n")
print("Generated 32 spherical meridian windows with offsets and layer controls")
