"""An independent estimate of the teddy bear's rounded volume, on a grid.

Shares no code with the kernel. Near the middle vertex the teddy bear with
legs of side 2 is the union U of three quarter-spaces {y<=2, z<=2},
{x<=2, z<=2} and {x<=2, y<=2}. Rolling a ball of radius 1 over the convex
edges opens U: each quarter-space becomes the quarter-space {<=1, <=1}
grown by 1, so the distance from a point to the opened solid O is known in
closed form. Rolling a ball over what is then concave closes O: a point
outside O is filled when no ball of radius 1 that stays outside O reaches
it. The ball centres that stay outside are found exactly from the distance,
and the distance from each grid point to those centres by a Euclidean
distance transform, which is the only gridded step.

Prints the volume filled where x, y, z >= 1, which leaves out the straight
parts of the concave rounds, at several grid steps and extrapolated. The
kernel's figure for the same region is its convex-first volume less
30.654369908 + 3 (1 - pi/4): the opened solid and the straight rounds.

    python3 demos/fillets/teddy_grid_volume.py [STEP...]
"""
import sys

import numpy as np
from scipy import ndimage


def filled(h):
    low, high = 0.0, 4.2
    n = int(round((high - low) / h))
    axis = low + (np.arange(n) + 0.5) * h
    x, y, z = np.meshgrid(axis, axis, axis, indexing="ij", sparse=True)
    over = [np.maximum(v - 1.0, 0.0) for v in (x, y, z)]
    # Distance to each grown quarter-space's core, least over the three.
    core = np.minimum(
        np.minimum(np.hypot(over[1], over[2]), np.hypot(over[0], over[2])),
        np.hypot(over[0], over[1]),
    )
    inside = core <= 1.0
    # Centres of unit balls outside O are at distance 2 or more from a core.
    blocked = core < 2.0
    reach = ndimage.distance_transform_edt(blocked, sampling=h)
    region = (x >= 1.0) & (y >= 1.0) & (z >= 1.0) & (x <= 3.2) & (y <= 3.2) & (z <= 3.2)
    return np.count_nonzero(~inside & (reach > 1.0) & region) * h**3


if __name__ == "__main__":
    steps = [float(s) for s in sys.argv[1:]] or [0.04, 0.02, 0.01]
    values = [filled(h) for h in steps]
    for h, v in zip(steps, values):
        print(f"h={h}: filled={v:.6f}")
    if len(values) >= 2:
        (h0, v0), (h1, v1) = zip(steps[-2:], values[-2:])
        print(f"extrapolated to h=0: {v1 + (v1 - v0) * h1 / (h0 - h1):.6f}")
    print(f"kernel, convex first: {31.658983701666 - 30.654369908 - 3 * (1 - np.pi / 4):.6f}")
