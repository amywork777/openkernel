"""Reproduce support edits outside the temporary builder's default size box."""
import argparse
import json
import math
from pathlib import Path
from openkernel import Sheet, Sphere
parser = argparse.ArgumentParser()
parser.add_argument("--output", default=".referee/translated-sheet-windows")
parser.add_argument("--record-baseline", action="store_true")
args = parser.parse_args()
out = Path(args.output)
out.mkdir(parents=True, exist_ok=True)
cases = []
radius = 200.
for pose, centre in enumerate([(200., -300., 400.), (2000., -3000., 4000.), (-2000., 3000., -4000.)]):
    for reverse in [False, True]:
        original = Sheet.from_faces(Sphere(radius).moved(centre), [0])
        if reverse:
            original = original.reversed()
        stem = f"{pose}-{int(reverse)}"
        original.export_step(out / f"{stem}-original.step")
        original = Sheet.read(out / f"{stem}-original.step")
        assert original.is_valid
        for operation, u0, span in [("trim", .3, 1.1), ("extend", -8., 2.1)]:
            for i, v in enumerate([(-1.1, -.2), (.2, 1.1)]):
                key = f"{stem}-{operation}-{i}"
                factor = span * (math.sin(v[1])-math.sin(v[0]))
                source_area = factor * radius**2
                distance = 5. * (-1 if operation == "extend" else 1)
                r = radius + distance * (-1 if reverse else 1)
                volume = factor * abs(r**3-radius**3) / 3
                row = dict(key=key, centre=centre, distance=distance,
                           expected_source_area=source_area, expected_area=factor*r*r,
                           expected_volume=volume)
                try:
                    restored = getattr(original, operation)((u0, u0+span), v)
                    assert restored.is_valid and restored.counts == (1, 4, 4)
                    assert abs(restored.area-source_area)/source_area < 1e-8
                    restored.export_step(out / f"{key}-source.step")
                    restored.export_xt(out / f"{key}-source.x_t")
                    for ext in ["step", "x_t"]:
                        readback = Sheet.read(out / f"{key}-source.{ext}")
                        assert readback.is_valid and readback.counts == (1, 4, 4)
                        assert abs(readback.area-source_area)/source_area < 1e-8
                    shifted = restored.offset(distance)
                    layer = restored.thicken(distance)
                    assert shifted.is_valid and layer.is_valid
                    assert abs(shifted.area-factor*r*r)/(factor*r*r) < 1e-8
                    native_error = abs(layer.volume-volume)/volume
                    assert native_error < 1e-7, (key, native_error)
                    shifted.export_step(out / f"{key}-offset.step")
                    layer.export_step(out / f"{key}-layer.step")
                    row.update(source=f"{key}-source.step", offset=f"{key}-offset.step",
                               layer=f"{key}-layer.step", native_relative_volume_error=native_error,
                               accepted=True)
                except Exception as exc:
                    if not args.record_baseline:
                        raise
                    row.update(accepted=False, error=f"{type(exc).__name__}: {exc}")
                cases.append(row)
assert len(cases) == 24
(out / "cases.json").write_text(json.dumps(cases, indent=2)+"\n")
print("Generated 24 translated spherical windows with offsets and layer controls",
      "accepted", sum(r["accepted"] for r in cases))
