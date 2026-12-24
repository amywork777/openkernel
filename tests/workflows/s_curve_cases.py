"""The S-curve plate workflow as a parametric family, with exact answers.

A designer draws a closed outline whose top edge is a straight line, an
S-shaped spline tangent to it, and another straight line tangent to the
spline; rounds the sketch's corners; extrudes it; and perhaps rounds the
solid's top or bottom edges. This file writes that family down as plain
numbers, so that every kernel is given the same outline, and works out what
the finished solid's volume and area must be without any kernel:

- a sketch round of radius R at a corner that turns by t takes away
  R^2 (tan(t/2) - t/2) of area and R (2 tan(t/2) - t) of length;
- the section of a rounded rim a little below the top is the outline moved
  inwards by d, whose area is A - L d + K d^2, where K is half the turning of
  the smooth parts plus tan(t/2) for every corner left sharp. Integrating
  over the quarter circle gives the closed forms in `exact`.

Only the area under a polynomial spline (exact by Gauss quadrature) and its
length (converged quadrature, checked below) are numbers rather than formulas.

    python tests/workflows/s_curve_cases.py          # rewrites s_curve_cases.txt
    python tests/workflows/s_curve_cases.py --check  # fails if it would change
"""
import functools
import math
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
NODES, WEIGHTS = np.polynomial.legendre.leggauss(16)


# Splines --------------------------------------------------------------------

class Spline:
    """A polynomial B-spline in the plane, clamped at both ends."""

    def __init__(self, degree, knots, points):
        self.p, self.t, self.c = degree, [float(k) for k in knots], np.array(points, float)
        assert len(self.t) == len(self.c) + degree + 1

    def reversed(self):
        a, b = self.t[0], self.t[-1]
        return Spline(self.p, [a + b - k for k in reversed(self.t)], self.c[::-1])

    def moved(self, by):
        return Spline(self.p, self.t, self.c + np.array(by, float))

    def spans(self):
        distinct = sorted(set(self.t))
        return list(zip(distinct, distinct[1:]))

    def derivative(self):
        p, t, c = self.p, self.t, self.c
        rise = [p * (c[i + 1] - c[i]) / (t[i + p + 1] - t[i + 1]) for i in range(len(c) - 1)]
        return Spline(p - 1, t[1:-1], rise)

    def at(self, u):
        """De Boor's evaluation at an array of parameters."""
        return np.array([self._one(float(x)) for x in np.atleast_1d(u)])

    def _one(self, x):
        p, t = self.p, self.t
        k = p
        while k < len(self.c) - 1 and x >= t[k + 1]:
            k += 1
        d = [self.c[j + k - p].copy() for j in range(p + 1)]
        for r in range(1, p + 1):
            for j in range(p, r - 1, -1):
                low = t[j + k - p]
                a = (x - low) / (t[j + 1 + k - r] - low)
                d[j] = (1 - a) * d[j - 1] + a * d[j]
        return d[p]


def bezier(points):
    n = len(points) - 1
    return Spline(n, [0.0] * (n + 1) + [1.0] * (n + 1), points)


def through(points, first, last):
    """The C2 cubic through `points`, by chord length, with these end
    derivative directions: what a sketcher draws through picked points."""
    q = np.array(points, float)
    chords = np.linalg.norm(np.diff(q, axis=0), axis=1)
    u = np.concatenate([[0.0], np.cumsum(chords)]) / chords.sum()
    knots = [0.0] * 4 + list(u[1:-1]) + [1.0] * 4
    n = len(q) + 2
    rows, right = np.zeros((n, n)), np.zeros((n, 2))
    unit = [Spline(3, knots, np.column_stack([np.eye(n)[i], np.zeros(n)])) for i in range(n)]
    for i in range(n):
        rows[: len(q), i] = unit[i].at(u)[:, 0]
        slope = unit[i].derivative()
        rows[len(q), i], rows[len(q) + 1, i] = slope.at([0.0, 1.0])[:, 0]
    right[: len(q)] = q
    right[len(q)], right[len(q) + 1] = first, last
    solved = np.linalg.solve(rows, right)
    solved[0], solved[-1] = q[0], q[-1]
    # Held exactly on the tangent lines, not to the solver's rounding.
    for end, near, way in ((0, 1, first), (-1, -2, last)):
        way = np.array(way, float) / np.linalg.norm(way)
        solved[near] = solved[end] + way * np.dot(solved[near] - solved[end], way)
    return Spline(3, knots, solved)


def quadrature(spline, parts):
    """Parameters and weights over every span, each cut into `parts`."""
    us, ws = [], []
    for a, b in spline.spans():
        cuts = np.linspace(a, b, parts + 1)
        for low, high in zip(cuts, cuts[1:]):
            us.append(0.5 * (low + high) + 0.5 * (high - low) * NODES)
            ws.append(0.5 * (high - low) * WEIGHTS)
    return np.concatenate(us), np.concatenate(ws)


def spline_area(s):
    u, w = quadrature(s, 1)
    x, d = s.at(u), s.derivative().at(u)
    return 0.5 * float(np.sum(w * (x[:, 0] * d[:, 1] - x[:, 1] * d[:, 0])))


@functools.lru_cache(maxsize=None)
def spline_length(s):
    def total(parts):
        u, w = quadrature(s, parts)
        return float(np.sum(w * np.linalg.norm(s.derivative().at(u), axis=1)))
    coarse, fine = total(12), total(24)
    assert abs(coarse - fine) < 1e-12 * fine, (coarse, fine)
    return fine


# Outlines -------------------------------------------------------------------

def turn(a, b):
    return math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])


def unit(v):
    v = np.array(v, float)
    return v / np.linalg.norm(v)


class Outline:
    """Closed and anticlockwise: a start, then ('line', to) and
    ('spline', Spline) sides. `corners` are the sides that start at a corner."""

    def __init__(self, sides):
        self.sides = sides
        self.starts, at = [], np.array(sides[-1][1], float)
        for kind, what in sides:
            self.starts.append(at)
            at = np.array(what, float) if kind == "line" else what.c[-1]
        ways = [self._ways(i) for i in range(len(sides))]
        self.turns = [turn(ways[i - 1][1], ways[i][0]) for i in range(len(sides))]
        self.corners = [i for i, t in enumerate(self.turns) if abs(t) > 1e-9]
        assert all(abs(t) < 1e-14 for i, t in enumerate(self.turns) if i not in self.corners)

    def _ways(self, i):
        kind, what = self.sides[i]
        if kind == "line":
            way = unit(np.array(what, float) - self.starts[i])
            return way, way
        return unit(what.c[1] - what.c[0]), unit(what.c[-1] - what.c[-2])

    def length_of(self, i):
        kind, what = self.sides[i]
        if kind == "line":
            return float(np.linalg.norm(np.array(what, float) - self.starts[i]))
        return spline_length(what)

    def area(self):
        total = 0.0
        for (kind, what), a in zip(self.sides, self.starts):
            total += 0.5 * (a[0] * what[1] - a[1] * what[0]) if kind == "line" else spline_area(what)
        return total

    def largest_sketch_round(self):
        """The radius at which some straight side is used up."""
        limit = math.inf
        for i, (kind, _) in enumerate(self.sides):
            if kind != "line":
                continue
            j = (i + 1) % len(self.sides)
            use = sum(math.tan(abs(self.turns[c]) / 2) for c in (i, j) if c in self.corners)
            if use:
                limit = min(limit, self.length_of(i) / use)
        return limit

    def rounded(self, radius):
        """The outline with every corner rounded, drawn out in full: lines,
        splines and ('arc', to, centre, anticlockwise). Used-up lines go."""
        n, out = len(self.sides), []
        cut = [radius * math.tan(abs(self.turns[i]) / 2) if i in self.corners else 0.0
               for i in range(n)]
        for i, (kind, what) in enumerate(self.sides):
            j = (i + 1) % n
            begin, way = self.starts[i], self._ways(i)[0]
            if cut[i]:
                normal = np.array([-way[1], way[0]]) * math.copysign(1.0, self.turns[i])
                touch = begin + way * cut[i]
                out.append(("arc", touch, touch + normal * radius, self.turns[i] > 0))
            if kind == "spline":
                assert not cut[i] and not cut[j]
                out.append((kind, what))
            elif self.length_of(i) - cut[i] - cut[j] > 1e-9:
                end = np.array(what, float)
                out.append(("line", end - way * cut[j]))
        return out


@functools.lru_cache(maxsize=None)
def tightest_convex_bend(outline):
    """The smallest radius a spline side bends round the material with."""
    least = math.inf
    for kind, s in outline.sides:
        if kind != "spline":
            continue
        d1 = s.derivative()
        d2 = d1.derivative()
        u = np.unique(np.concatenate([np.linspace(a, b, 801) for a, b in s.spans()]))
        a, b = d1.at(u), d2.at(u)
        bend = (a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]) / np.linalg.norm(a, axis=1) ** 3
        if bend.max() > 0:
            least = min(least, 1.0 / bend.max())
    return least


def samples(drawn, per=160):
    """Points round a drawn outline with the way into the material."""
    points, inward = [], []
    at = _end(drawn[-1])
    for side in drawn:
        if side[0] == "line":
            to = np.array(side[1], float)
            way = unit(to - at)
            for f in np.linspace(0, 1, per):
                points.append(at + (to - at) * f)
                inward.append([-way[1], way[0]])
        elif side[0] == "arc":
            _, to, centre, left = side
            a, b = at - centre, to - centre
            angle = turn(a, b)
            for f in np.linspace(0, 1, per):
                c, s = math.cos(angle * f), math.sin(angle * f)
                r = np.array([a[0] * c - a[1] * s, a[0] * s + a[1] * c])
                points.append(centre + r)
                inward.append(-unit(r) if left else unit(r))
        else:
            s = side[1]
            u = np.linspace(s.t[0], s.t[-1], 4 * per)
            x, d = s.at(u), s.derivative().at(u)
            d /= np.linalg.norm(d, axis=1)[:, None]
            points += list(x)
            inward += [[-q[1], q[0]] for q in d]
        at = _end(side)
    return np.array(points), np.array(inward)


def _end(side):
    return side[1].c[-1] if side[0] == "spline" else np.array(side[1], float)


def clear_inside(drawn, reach, sharp):
    """Whether the outline moved in by `reach` keeps its distance from every
    other part of the outline, so no round of that radius meets another."""
    x, n = samples(drawn)
    centres = x + n * reach
    keep = np.ones(len(x), bool)
    for q in sharp:  # rounds meet at a sharp corner by design: a mitre
        keep &= np.linalg.norm(x - q, axis=1) >= 3.0 * reach
    for some in np.array_split(centres[keep], 1 + keep.sum() // 400):
        gaps = np.min(np.sum((some[:, None, :] - x[None, :, :]) ** 2, axis=2), axis=1)
        if len(some) and gaps.min() < (reach * (1 - 2e-3)) ** 2:
            return False
    return True


# The answers ------------------------------------------------------------------

def exact(outline, R, h, rim, r):
    """Volume, area and the face count with one face to a side."""
    A, L = outline.area(), sum(outline.length_of(i) for i in range(len(outline.sides)))
    sides = len(outline.rounded(R)) if R else len(outline.sides)
    sharp = 0.0
    for i in outline.corners:
        t = abs(outline.turns[i])
        if R:
            A -= math.copysign(1.0, outline.turns[i]) * R * R * (math.tan(t / 2) - t / 2)
            L -= R * (2 * math.tan(t / 2) - t)
        else:
            sharp += math.tan(outline.turns[i] / 2) - outline.turns[i] / 2
    K = math.pi + sharp
    corner = r * r * (1 - math.pi / 4)
    if rim == "chain":
        run = sum(outline.length_of(i) for i in chain(outline))
        return (A * h - run * corner,
                2 * A + L * h - 2 * run * r + run * r * math.pi / 2 - 2 * corner,
                sides + 2 + 3)
    n = {"none": 0, "top": 1, "both": 2}[rim]
    volume = A * h - n * (L * corner - K * r ** 3 * (5 / 3 - math.pi / 2))
    area = (L * (h - n * r) + (2 - n) * A + n * (A - L * r + K * r * r)
            + n * r * (L * math.pi / 2 - 2 * K * r * (math.pi / 2 - 1)))
    return volume, area, sides + 2 + n * sides


def chain(outline):
    """The first S-curve and the straight sides tangent to it."""
    i = next(i for i, side in enumerate(outline.sides) if side[0] == "spline")
    return [i - 1, i, i + 1]


# The family -------------------------------------------------------------------

def way(degrees, size):
    return np.array([math.cos(math.radians(degrees)), math.sin(math.radians(degrees))]) * size


def curves():
    """Each S-curve from its left end at the origin, with its end slopes."""
    o = np.array([0.0, 0.0])
    def cubic(end, a, b, first=0.0, last=0.0):
        end = np.array(end, float)
        return bezier([o, o + way(first, a), end - way(last, b), end]), first, last
    quintic = bezier([(0, 0), (7, 0), (15, 0), (21, 13), (29, 13), (36, 13)])
    return {
        "gentle": cubic((40, 12), 16, 16),
        "steep": cubic((30, 24), 22, 22),
        "lopsided": cubic((40, 14), 8, 26),
        "falling": cubic((38, -11), 17, 13),
        "sloped": cubic((38, 13), 15, 15, 20.0, -12.0),
        "overhang": cubic((22, 26), 34, 34),
        "picked": (through([(0, 0), (9, 1.5), (18, 7), (28, 12.5), (38, 14)], (38, 0), (42, 0)), 0.0, 0.0),
        "wavy": (through([(0, 0), (8, 5), (17, -3), (27, 6), (36, -2), (46, 4)], (30, 0), (30, 0)), 0.0, 0.0),
        "quintic": (quintic, 0.0, 0.0),
    }


def plate(curve, first, last, leads, base, ribbon=False, notch=False):
    """The outline under (or, for a ribbon, between copies of) an S-curve."""
    left, right = leads
    up = curve.moved((left * math.cos(math.radians(first)), base + left * math.sin(math.radians(first))))
    a, b = up.c[0], up.c[-1]
    A, B = a - way(first, left), b + way(last, right)
    A = np.array([0.0, A[1]])
    if ribbon:
        low = up.moved((0, -base))
        drop = np.array([0, -base])
        bottom = [("line", low.c[0]), ("spline", low), ("line", B + drop)]
        begin = A + drop
    else:
        begin = np.array([0.0, 0.0])
        bottom = [("line", (B[0], 0.0))]
        if notch:
            m, w, d = 0.5 * B[0], 5.0, 5.0
            bottom = [("line", p) for p in
                      [(m - w, 0), (m - w, d), (m + w, d), (m + w, 0), (B[0], 0.0)]]
    return Outline(bottom + [("line", B), ("line", b), ("spline", up.reversed()), ("line", A), ("line", begin)])


def outlines():
    """Name -> outline, each curve with long, short and uneven leads."""
    made = {}
    for name, (curve, first, last) in curves().items():
        low = min(0.0, curve.c[:, 1].min())
        for leads, tag in (((10, 10), "long"), ((3, 7), "short")):
            made[f"{name}-{tag}"] = plate(curve, first, last, leads, 13 - low)
    all_curves = curves()
    for name in ("gentle", "picked"):
        made[f"{name}-ribbon"] = plate(*all_curves[name], (9, 6), 11, ribbon=True)
    made["gentle-notch"] = plate(*all_curves["gentle"], (8, 8), 15, notch=True)
    return made


HEIGHTS = (12.0, 1.5, 70.0)


def cases():
    out, k = [], 0

    def add(group, name, outline, R, h, rim="none", r=0.0, route="sketch", answer=True, tag=""):
        if rim in ("top", "both", "chain") and answer:
            sharp = [] if R else [outline.starts[i] for i in outline.corners]
            drawn = outline.rounded(R) if R else outline.sides
            assert clear_inside(drawn, r, sharp), (name, R, h, rim, r)
        out.append(dict(id=f"{group}-{name}-{tag}", outline=outline, R=R, h=h, rim=rim, r=r, route=route,
                        exact=exact(outline, R, h, rim, r) if answer else None))

    for name, o in outlines().items():
        limit = o.largest_sketch_round()
        # A: draw, round the sketch's corners, extrude.
        for f in (0.0, 0.3, 0.7, 0.99, 1.0):
            h = HEIGHTS[k % 3]
            k += 1
            add("extrude", name, o, limit * f, h, tag=f"R{int(f * 100):03d}-h{h:g}")
        # B: extrude the sharp sketch, then round the upright edges.
        for f in (0.3, 0.99):
            h = HEIGHTS[k % 3]
            k += 1
            add("uprights", name, o, limit * f, h, route="solid", tag=f"R{int(f * 100):03d}-h{h:g}")
        # C: also round the rims of the finished solid.
        concave = any(o.turns[i] < 0 for i in o.corners)
        for f in (0.0, 0.5, 0.99):
            if concave and f == 0.0:
                continue  # a sharp inside corner has no single agreed answer
            R = limit * f
            for rim, n in (("top", 1), ("both", 2)):
                for g in (0.3, 0.95):
                    h = HEIGHTS[k % 3]
                    k += 1
                    # Past a sharp corner the mitre must stay between straight
                    # sides, which is the same limit as for a sketch round.
                    most = min(tightest_convex_bend(o), h / n, R or limit, 6.0)
                    drawn, sharp = (o.rounded(R), []) if R else (o.sides, [o.starts[i] for i in o.corners])
                    while not clear_inside(drawn, 0.95 * most, sharp):
                        most *= 0.9
                    add("rim", name, o, R, h, rim, g * most, tag=f"R{int(f * 100):03d}-{rim}{int(g * 100):02d}-h{h:g}")
        # D: a rim as tight as the sketch rounds, whose corners are balls.
        R = min(0.5 * limit, 0.8 * tightest_convex_bend(o))
        if clear_inside(o.rounded(R), R, []):
            add("ball", name, o, R, 12.0 if R < 11 else 70.0, "top", R, tag="top")
        # E: only the S-curve and its straight ends, stopping at the end walls.
        if all(abs(abs(o.turns[c]) - math.pi / 2) < 1e-12 for c in o.corners):
            for g in (0.3, 0.95):
                most = min(tightest_convex_bend(o), 12.0, 6.0)
                while not clear_inside(o.sides, 0.95 * most, [o.starts[i] for i in o.corners]):
                    most *= 0.9
                add("chain", name, o, 0.0, 12.0, "chain", g * most, tag=f"r{int(g * 100):02d}")
        # F: a sketch round too large for its lines has no answer: refuse it.
        add("toolarge", name, o, limit * 1.05, 12.0, answer=False, tag="R105")
    names = [c["id"] for c in out]
    assert len(set(names)) == len(names)
    return out


# The file ---------------------------------------------------------------------

def number(x):
    return repr(float(x) + 0.0)


def write_sides(sides):
    lines = []
    for side in sides:
        if side[0] == "line":
            lines.append("line " + " ".join(map(number, side[1])))
        elif side[0] == "arc":
            _, to, centre, left = side
            lines.append("arc " + " ".join(map(number, [*to, *centre])) + (" left" if left else " right"))
        else:
            s = side[1]
            lines.append(f"spline {s.p} {len(s.c)} " + " ".join(map(number, [*s.t, *s.c.ravel()])))
    return lines


def text():
    lines = ["# Written by s_curve_cases.py. Do not edit.",
             "# case ID / route / round R corners... / height / rim KIND r sides... / exact volume area faces (or: refuse)",
             "# outline: the sides as drawn; rounded: the same with the sketch rounds drawn by hand"]
    for c in cases():
        o = c["outline"]
        lines += ["", f"case {c['id']}", f"route {c['route']}",
                  f"round {number(c['R'])} " + " ".join(map(str, o.corners)),
                  f"height {number(c['h'])}",
                  f"rim {c['rim']} {number(c['r'])}" + ("".join(f" {i}" for i in chain(o)) if c["rim"] == "chain" else "")]
        lines.append("refuse" if c["exact"] is None else
                     f"exact {number(c['exact'][0])} {number(c['exact'][1])} {c['exact'][2]}")
        lines += ["outline", *write_sides(o.sides)]
        if c["R"] and c["exact"]:
            lines += ["rounded", *write_sides(o.rounded(c["R"]))]
        lines.append("end")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    path = HERE / "s_curve_cases.txt"
    made = text()
    if "--check" in sys.argv:
        sys.exit(0 if path.read_text() == made else "s_curve_cases.txt is out of date")
    path.write_text(made)
    print(made.count("\ncase "), "cases")
