"""Localize mass discrepancies to individual face measurements, without rescoring.

All section dimensions and returned face areas are in mm and mm². Use
the native face areas only for a diagnostic flux balance. They are never
inputs to either the kernel or the parity checks.
"""

from math import fsum, pi, tau
import csv
import sys

import noise
from noise_replay import DETAIL


def balance():
    for seed, kind, args, native, faces, _ in noise.read(DETAIL):
        if kind not in ("boss", "breakout", "counterbore", "seal"):
            continue
        w, d, h, r, outer, _, q = args
        if kind == "seal":
            # Outer ring with two through holes and inner ring with a bore.
            base = top = pi * ((w / 2) ** 2 - outer**2 - 2 * (0.04 * w) ** 2 + r**2 - (r * q) ** 2)
            outward = (w / 2, r)
        else:
            # On a drilled post the cap retains the larger imprint.
            count = 2 if kind == "counterbore" else 1
            bit = r * q if kind == "boss" else r
            base = w * d - count * pi * bit**2
            top = w * d - count * pi * r**2
            outward = ()

        caps = [0.0, 0.0]
        walls = []
        for surface, nx, ny, size, area in faces:
            if surface == 1 and nx == ny == 0:
                i = int(abs(size - h) < 1e-8)
                if abs(size - i * h) > 1e-8:
                    raise ValueError("unexpected axial step")
                caps[i] += area
            elif surface == 2:
                sign = 1 if any(abs(radius - size) < 1e-8 for radius in outward) else -1
                walls.append((sign * size, area - tau * size * h))
        if not walls or min(caps) <= 0:
            raise ValueError("missing wall or cap")
        db, dt = caps[0] - base, caps[1] - top
        # About the midplane the two caps have lever arm h/2. On
        # complete round walls the lateral offset integrates to zero.
        nominal = base * h + (top - base) * h / 6
        dv = native[2] * 1e9 - nominal
        flux = (db + dt) * h / 6 + fsum(radius * da for radius, da in walls) / 3
        yield dict(
            seed=seed,
            kind=kind,
            base_delta_mm2=db,
            top_delta_mm2=dt,
            wall_delta_mm2=fsum(da for _, da in walls),
            volume_delta_mm3=dv,
            projected_delta_mm3=flux,
            residual_rel=abs(dv - flux) / nominal,
        )


if __name__ == "__main__":
    data = list(balance())
    writer = csv.DictWriter(sys.stdout, data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
