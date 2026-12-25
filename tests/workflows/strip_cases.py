"""A thin wall that follows an S-curve, with big rounds along its long edges.

A designer draws a spline with a straight line tangent at each end, offsets
the sketch by the wall's thickness, closes it with a straight cut at each
end, extrudes the band upright, and rounds a long edge of the solid: an edge
that runs along a line, the whole spline and the other line, and out through
the flat ends. This file writes a family of those down as plain numbers.

The offset of a polynomial spline is not one itself. As a CAD system does,
the second side of the wall is a cubic spline that touches the offset at
many points and is within 1e-6 of it, and every kernel is given that same spline.

The answers come from no kernel. The strip between a run of sides and the run
moved inwards by d has area L d - K d^2, where K is half of what the run
turns through, plus half the cotangent of the angle inside the wall at each
end it stops at, or plus tan(t/2) at each sharp corner where two rounds meet.
Integrating that over a quarter circle gives the closed forms in `exact`.

    python tests/workflows/strip_cases.py          # rewrites strip_cases.txt
    python tests/workflows/strip_cases.py --check  # fails if it would change
"""
import math
import sys

import numpy as np

from s_curve_cases import HERE, Outline, Spline, curves, number, through, turn, way, write_sides

# The sides of a band, in the order they are drawn: along the low side, up
# one end, back along the high side and down the other end.
LOW, RIGHT, HIGH, LEFT = [0, 1, 2], [3], [4, 5, 6], [7]
CLOSE = 1e-6
QUARTER = 1 - math.pi / 4


def hermite(u, points, slopes):
    """The cubics between points at `u` with these derivatives, as one
    spline with double knots, so it need be no smoother than what it follows."""
    q, d, step = np.array(points, float), np.array(slopes, float), np.diff(u)[:, None] / 3
    after, before = q[:-1] + d[:-1] * step, q[1:] - d[1:] * step
    inner = np.stack([after, before], axis=1).reshape(-1, 2)
    knots = [0.0] * 4 + [float(k) for k in np.repeat(u[1:-1], 2)] + [1.0] * 4
    return Spline(3, knots, np.concatenate([q[:1], inner, q[-1:]]))


def bends(spline, u):
    """The curvature, positive to the left."""
    a, b = spline.derivative().at(u), spline.derivative().derivative().at(u)
    return (a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]) / np.linalg.norm(a, axis=1) ** 3


def beside(spline, by):
    """The spline a distance to the right of another."""
    slope = spline.derivative()

    def moved(u):
        d = slope.at(u)
        n = np.column_stack([d[:, 1], -d[:, 0]]) / np.linalg.norm(d, axis=1)[:, None]
        return spline.at(u) + n * by

    u = np.unique(np.concatenate([np.linspace(a, b, 5) for a, b in spline.spans()]))
    while len(u) < 400:
        made = hermite(u, moved(u), slope.at(u) * (1 + bends(spline, u) * by)[:, None])
        fine = u[:-1, None] + np.diff(u)[:, None] * np.linspace(0, 1, 9)[None, :]
        gap = np.linalg.norm(made.at(fine.ravel()) - moved(fine.ravel()), axis=1).reshape(fine.shape)
        far = gap.max(axis=1) > CLOSE
        if not far.any():
            return made
        u = np.sort(np.concatenate([u, 0.5 * (u[:-1] + u[1:])[far]]))
    raise ValueError("no spline close enough to the offset")


def band(curve, first, last, leads, thick, cuts=(0.0, 0.0)):
    """The wall under an S-curve. `cuts` lean its ends from square, in
    degrees, out along the low side."""
    left, right = leads
    low = beside(curve, thick)
    A, B = curve.c[0] - way(first, left), curve.c[-1] + way(last, right)
    down = lambda angle: way(angle - 90.0, thick)
    lean = [thick * math.tan(math.radians(c)) for c in cuts]
    C = A + down(first) - way(first, lean[0])
    D = B + down(last) + way(last, lean[1])
    return Outline([("line", low.c[0]), ("spline", low), ("line", D), ("line", B),
                    ("line", curve.c[-1]), ("spline", curve.reversed()), ("line", A), ("line", C)])


def tightest(curve):
    """The smallest radius the curve bends with towards the wall's inside."""
    u = np.unique(np.concatenate([np.linspace(a, b, 2001) for a, b in curve.spans()]))
    return 1.0 / max(1e-9, float((-bends(curve, u)).max()))


def exact(o, h, r, picks):
    """Volume, area and faces. `picks` are runs of sides at one height; a run
    of every side is a loop."""
    n = len(o.sides)
    A, L = o.area(), sum(o.length_of(i) for i in range(n))
    volume, area, faces = A * h, 2 * A + L * h, n + 2
    for _, run in picks:
        long = sum(o.length_of(i) for i in run)
        loop = len(run) == n
        K = ends = 0.0
        for k, i in enumerate(run):
            kind, s = o.sides[i]
            if kind == "spline":
                # Less than half a turn, so the end tangents say how much.
                a, b = o._ways(i)
                K += turn(a, b) / 2
            if i in o.corners and (loop or k):
                K += math.tan(o.turns[i] / 2)
        if not loop:
            for corner in (run[0], (run[-1] + 1) % n):
                inside = math.pi - o.turns[corner]
                K += 0.5 / math.tan(inside)
                ends += r * r * QUARTER / math.sin(inside)
        volume -= long * r * r * QUARTER - K * r ** 3 * (5 / 3 - math.pi / 2)
        area -= (long * r - K * r * r) + long * r + ends
        area += r * (long * math.pi / 2 - 2 * K * r * (math.pi / 2 - 1))
        faces += len(run)
    return volume, area, faces


def shapes():
    """The S-curves of the plates, but for one that bends too tightly to have
    a wall beside it. A wider one with as many bends stands in for it."""
    made = {name: curve for name, curve in curves().items() if name != "wavy"}
    snake = through([(0, 0), (15, 5), (30, -2), (45, 5), (60, 0)], (62, 0), (62, 0))
    return {**made, "snake": (snake, 0.0, 0.0)}


def cases():
    """Name, outline, height, radius and the edges rounded."""
    out, turnstile = [], 0
    heights = (12.0, 30.0, 9.0)
    both = LOW + RIGHT + HIGH + LEFT

    def add(kind, shape, o, h, r, picks, part):
        out.append(dict(id=f"{kind}-{shape}-r{round(100 * part):03d}", outline=o, h=h, r=r, picks=picks,
                        exact=exact(o, h, r, picks)))

    for name, (curve, first, last) in shapes().items():
        room = tightest(curve)
        for tag, thick, leads in (("thin", 2.0, (10, 10)), ("thick", min(8.0, 0.7 * room), (12, 6))):
            assert thick < room, (name, thick, room)
            shape, o = f"{name}-{tag}", band(curve, first, last, leads, thick)
            h = heights[turnstile % 3]
            turnstile += 1
            most = lambda n: min(thick, 0.95 * h / n)
            # One long edge at the bottom, on either side of the wall.
            for part in (0.3, 0.6, 0.95, 1.0):
                add("high", shape, o, h, part * most(1), [("bottom", HIGH)], part)
            for part in (0.6, 0.95):
                add("low", shape, o, h, part * most(1), [("bottom", LOW)], part)
            # Both bottom edges, the top and bottom of one side, all four.
            for part in (0.3, 0.475):
                add("pair", shape, o, h, part * most(1), [("bottom", HIGH), ("bottom", LOW)], part)
            for part in (0.3, 0.9):
                add("stack", shape, o, h, part * most(2), [("bottom", HIGH), ("top", HIGH)], part)
            add("four", shape, o, h, 0.45 * most(1),
                [(z, side) for z in ("bottom", "top") for side in (HIGH, LOW)], 0.45)
            # The whole bottom, round the ends as well, whose uprights stay sharp.
            for part in (0.3, 0.475):
                add("loop", shape, o, h, part * most(1), [("bottom", both)], part)
            # Ends cut at a slant, so the round runs out through them askew.
            slant = band(curve, first, last, leads, thick, (25.0, -35.0))
            for part in (0.3, 0.9):
                add("slant", shape, slant, h, part * most(1), [("bottom", HIGH)], part)
            add("slantlow", shape, slant, h, 0.9 * most(1), [("bottom", LOW)], 0.9)
    names = [c["id"] for c in out]
    assert len(set(names)) == len(names)
    return out


def text():
    lines = ["# Written by strip_cases.py. Do not edit.",
             "# case ID / height / fillet r / pick bottom|top sides... / exact volume area faces / outline"]
    for c in cases():
        lines += ["", f"case {c['id']}", f"height {number(c['h'])}", f"fillet {number(c['r'])}"]
        lines += [f"pick {z} " + " ".join(map(str, run)) for z, run in c["picks"]]
        v, a, f = c["exact"]
        lines += [f"exact {number(v)} {number(a)} {f}", "outline", *write_sides(c["outline"].sides), "end"]
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    path = HERE / "strip_cases.txt"
    made = text()
    if "--check" in sys.argv:
        sys.exit(0 if path.read_text() == made else "strip_cases.txt is out of date")
    path.write_text(made)
    print(made.count("\ncase "), "cases")
