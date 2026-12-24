"""Classic CAD workflows that break kernels, as parametric families.

Every case is a short list of the steps a designer takes (steps are explained
at the top of classic_cases.txt) and the volume and area the part must end up
with, worked out here without any kernel. Two facts do most of the work:

- moving a closed outline of area A and length L inwards by d leaves
  A - L d + K d^2 and L - 2 K d, where K is half the angle its smooth parts
  turn through plus tan(t/2) for every sharp corner of angle t. A part whose
  sections are all the same outline moved inwards (a drafted boss with rounds
  at its foot and top, a chamfered or rounded rim, a shell) then has volume
  and area that are one integral each over its profile (`Stack`);
- the rest are prisms, solids of revolution (Pappus) and holes through a
  surface of known height, integrated to rounding (`integral`).

    python tests/workflows/classic_cases.py          # rewrites classic_cases.txt
    python tests/workflows/classic_cases.py --check  # fails if it would change
"""
import math
import sys
from pathlib import Path

PI = math.pi
HERE = Path(__file__).resolve().parent
CASES = []
KEY = """\
# Written by classic_cases.py. Do not edit.
# Each case builds one part, a step a line. Solids go on a stack; add, cut and
# common take the last two. A pick is a point on the wanted edge or face.
#   box x0 y0 z0 x1 y1 z1 / cylinder x y z ax ay az radius height / ball x y z r
#   prism z height SIDES / spin degrees SIDES (outline in x, z turned about z)
#     sides: L x y (line to) or A x y cx cy left|right (arc to, about)
#   coil R pitch r z turns (a disc of radius r swept along a helix from (R, 0, z))
#   fillet r PICKS / chamfer d PICKS / vary r0 r1 START PICK / shell t OPEN-FACE-PICKS
#     (a pick carries on along the edges that run on smoothly from it)
#   offset d FACE-PICK / draft degrees z FACE-PICKS (about the plane at z, pulled up)
#   exact volume area faces, more than once where conventions differ
"""


def integral(f, a, b, cuts=()):
    """Tanh-sinh quadrature between a, any cuts, and b: it does not mind the
    square roots a circle has at the ends of a piece."""
    total, stops = 0.0, sorted({a, b, *(c for c in cuts if a < c < b)})
    for low, high in zip(stops, stops[1:]):
        half, h, part = (high - low) / 2, 1 / 32, 0.0
        for k in range(-120, 121):
            s = PI / 2 * math.sinh(k * h)
            if abs(s) > 340:
                continue
            w = PI / 2 * math.cosh(k * h) / math.cosh(s) ** 2
            near = half / (math.exp(abs(s)) * math.cosh(s))  # from the nearer end
            x = low + near if s < 0 else high - near
            if low < x < high:
                part += w * f(x)
        total += part * half * h
    return total


class Outline:
    """What moving an outline sideways needs to know of it."""

    def __init__(self, area, length, k):
        self.a, self.l, self.k = area, length, k

    def area(self, d):
        return self.a - self.l * d + self.k * d * d

    def length(self, d):
        return self.l - 2 * self.k * d


def polygon(corners, radius=0.0, inward=0.0):
    """A right-angled polygon with its corners rounded. `corners` are points,
    `radius` at outward corners and `inward` at inward ones."""
    n = len(corners)
    area = length = k = 0.0
    for i, (x, y) in enumerate(corners):
        (px, py), (nx, ny) = corners[i - 1], corners[(i + 1) % n]
        area += (x * ny - nx * y) / 2
        length += math.dist((x, y), (nx, ny))
        out = (x - px) * (ny - y) - (y - py) * (nx - x) > 0
        r = radius if out else inward
        area -= (1 if out else -1) * (1 - PI / 4) * r * r
        length -= (2 - PI / 2) * r
        # A sharp inward corner opens into an arc when moved outwards only.
        k += (PI / 4 if r else 1.0) if out else -(PI / 4 if r else 1.0)
    return Outline(area, length, k)


def rectangle(a, b, r=0.0):
    return polygon([(0, 0), (a, 0), (a, b), (0, b)], r)


def disc(r):
    return Outline(PI * r * r, 2 * PI * r, PI)


class Stack:
    """A solid whose section at every height is one outline moved inwards."""

    def __init__(self, outline):
        self.outline, self.volume, self.side = outline, 0.0, 0.0

    def line(self, d0, d1, height):
        o, slope = self.outline, math.hypot(d1 - d0, height)
        at = lambda s: d0 + (d1 - d0) * s
        self.volume += height * integral(lambda s: o.area(at(s)), 0, 1)
        self.side += slope * integral(lambda s: o.length(at(s)), 0, 1)
        return self

    def arc(self, d, r, start, end):
        """Round a centre moved in by d; the angle is from outwards, up."""
        o = self.outline
        at = lambda t: d - r * math.cos(t)
        self.volume += integral(lambda t: o.area(at(t)) * r * math.cos(t), start, end)
        self.side += abs(integral(lambda t: o.length(at(t)) * r, start, end))
        return self


def num(x):
    return repr(round(float(x), 12) + 0.0)


def words(*items):
    return " ".join(num(i) if isinstance(i, (int, float)) else i for i in items)


def case(name, steps, *exact, faces):
    lines = [f"case {name}"] + [words(*s) for s in steps]
    lines += [words("exact", v, a, str(faces)) for v, a in exact] + ["end"]
    assert all(c.split("\n")[0] != lines[0] for c in CASES), name
    CASES.append("\n".join(lines))


def lines(points):
    return [w for p in points for w in ("L", *p)]


def rounds_top(outline, height, r):
    """A plate with its top rim rounded: volume, and area without the ends."""
    return Stack(outline).line(0, 0, height - r).arc(r, r, 0, PI / 2)


# Shell after fillet ---------------------------------------------------------

def shells():
    """An open tray whose walls are thinner than, equal to and thicker than
    its rounds: past the round's radius the inside corner must turn sharp."""
    h = 25.0
    shapes = {
        "box": [(0, 0), (60, 0), (60, 40), (0, 40)],
        "ell": [(0, 0), (60, 0), (60, 22), (26, 22), (26, 45), (0, 45)],
    }
    for shape, points in shapes.items():
        ups = [w for x, y in points for w in (x, y, h / 2)]
        for r, t in [(6, 1), (6, 3), (6, 5.9), (3, 3), (2, 3), (1, 3), (0.5, 4)]:
            for base in (False, True):
                if base and (shape == "ell" and r not in (6, 3)):
                    continue
                inner = [(x + sx * t, y + sy * t) for (x, y), (sx, sy) in zip(points, inset(points))]
                outer = polygon(points, r, r)
                hollow = polygon(inner, max(r - t, 0), r + t)
                steps = [("prism", 0, h, *lines(points[1:] + points[:1])), ("fillet", r, *ups)]
                if base:
                    steps.append(("fillet", r, 30, 0, 0))  # the whole tangent run
                    out, rest = rounds_top(outer, h, r), max(r - t, 0)
                    into = rounds_top(hollow, h - t, rest) if rest else Stack(hollow).line(0, 0, h - t)
                else:
                    out, rest = Stack(outer).line(0, 0, h), 0
                    into = Stack(hollow).line(0, 0, h - t)
                volume = out.volume - into.volume
                area = (out.side + outer.area(r if base else 0) + into.side + hollow.area(rest)
                        + outer.a - hollow.a)
                n = len(points)
                gone = r <= t
                sides = 2 * n + 1 + (2 * n if base else 0)
                convex = 4 if shape == "box" else 5
                inside = 2 * n + 1 + (2 * n if base else 0) if not gone else 2 * n - convex + 1
                steps.append(("shell", t, 5, 5, h))
                case(f"shell-{shape}-{'tray' if base else 'walls'}-r{r}-t{t}", steps,
                     (volume, area), faces=sides + inside + 1)


def inset(points):
    """Unit steps into the material, along x and y, at right-angled corners."""
    n, out = len(points), []
    for i, (x, y) in enumerate(points):
        (px, py), (nx, ny) = points[i - 1], points[(i + 1) % n]
        a, b = (x - px, y - py), (nx - x, ny - y)
        left = lambda v: (-v[1] / math.hypot(*v), v[0] / math.hypot(*v))
        (ax, ay), (bx, by) = left(a), left(b)
        out.append((ax + bx, ay + by))
    return out


# Holes through a fillet -----------------------------------------------------

def holes():
    """A row of holes that crosses the line where a rounded edge starts."""
    a, b, t, n = 80.0, 30.0, 12.0, 4
    for r in (3.0, 6.0):
        drop = lambda y: r - math.sqrt(max(r * r - (r - y) ** 2, 0.0)) if y < r else 0.0
        spots = [("across", 0.4 * r, r), ("centre", 0.6 * r, r * 1.0), ("touch-in", 0.3 * r, 0.7 * r),
                 ("touch-out", 0.5 * r, 1.5 * r), ("inside", 0.3 * r, 0.6 * r), ("open", 0.5 * r, 0.3 * r),
                 ("half", 0.5 * r, 0.0)]
        for name, q, e in spots:
            low = max(e - q, 0.0)
            half = lambda y: math.sqrt(max(q * q - (y - e) ** 2, 0.0))
            cuts = (r,)
            inside = integral(lambda y: 2 * half(y) * (t - drop(y)), low, e + q, cuts)
            # Over the round the surface is longer than its plan.
            turn = lambda y: math.acos(max(-1.0, min(1.0, 1 - y / r)))
            over = integral(lambda s: 2 * half(r * (1 - math.cos(s))) * r, turn(low), turn(min(e + q, r)))
            over += integral(lambda y: 2 * half(y), max(low, r), e + q) if e + q > r else 0.0
            plan = integral(lambda y: 2 * half(y), low, e + q)
            start = math.asin(max(-1.0, (0 - e) / q)) if e < q else -PI / 2
            stops = [math.asin((r - e) / q)] if abs(r - e) < q else []
            wall = 2 * integral(lambda s: q * (t - drop(e + q * math.sin(s))), start, PI / 2, stops)
            mouth = 2 * half(0.0) * (t - r) if e < q else 0.0
            volume = a * b * t - a * r * r * (1 - PI / 4) - n * inside
            area = (2 * a * b + 2 * (a + b) * t - a * (2 - PI / 2) * r - 2 * r * r * (1 - PI / 4)
                    + n * (wall - plan - over - mouth))
            xs = [13.0 + 18.0 * k for k in range(n)]
            drill = [s for x in xs for s in (("cylinder", x, e, -1, 0, 0, 1, q, t + 2), ("cut",))]
            block = [("box", 0, 0, 0, a, b, t)]
            faces = 7 + n + (0 if e >= q else n)
            exact = (volume, area)
            case(f"holes-{name}-r{num(r)}-last", block + [("fillet", r, 2, 0, t)] + drill, exact, faces=faces)
            edges = [2.0] if e >= q else [2.0] + [x + 9 for x in xs[:-1]] + [a - 2]
            case(f"holes-{name}-r{num(r)}-first",
                 block + drill + [("fillet", r, *(w for x in edges for w in (x, 0, t)))], exact, faces=faces)


# Fillets that use up a face -------------------------------------------------

def consumed():
    a, w, t = 60.0, 20.0, 14.0
    corner = 1 - PI / 4
    for share in (0.9, 0.999, 1.0):
        r = share * w / 2
        name = f"{share:g}"
        # Both long top edges: at a half the width the top is gone.
        flat = a * w * t - 2 * corner * r * r * a
        area = 2 * a * w + 2 * (a + w) * t - 2 * a * r * (2 - PI / 2) - 4 * corner * r * r
        case(f"consume-top-{name}", [("box", 0, 0, 0, a, w, t), ("fillet", r, 30, 0, t, 30, w, t)],
             (flat, area), faces=8 - (share == 1))
        # One edge as large as the wall is high: the wall is gone.
        r = share * t
        case(f"consume-wall-{name}", [("box", 0, 0, 0, a, w, t), ("fillet", r, 30, 0, t)],
             (a * w * t - corner * r * r * a,
              2 * a * w + 2 * (a + w) * t - a * r * (2 - PI / 2) - 2 * corner * r * r),
             faces=7 - (share == 1))
        # All four long edges of a square bar: at a half it is a rod.
        r = share * w / 2
        o = rectangle(w, w, r)
        case(f"consume-bar-{name}",
             [("box", 0, 0, 0, a, w, w), ("fillet", r, 30, 0, 0, 30, w, 0, 30, 0, w, 30, w, w)],
             (o.a * a, o.l * a + 2 * o.a), faces=10 - 4 * (share == 1))
        # The four uprights, and then the rim that runs round the top.
        o = rectangle(a, w, r)
        ups = [("box", 0, 0, 0, a, w, t), ("fillet", r, 0, 0, 5, a, 0, 5, a, w, 5, 0, w, 5)]
        case(f"consume-slot-{name}", ups, (o.a * t, o.l * t + 2 * o.a), faces=10 - 2 * (share == 1))
        for part in (0.5, 0.9, 1.0):
            q = part * r
            s = rounds_top(o, t, q)
            strips = 8 if share < 1 else 4
            gone = part == 1 and share == 1
            case(f"consume-pill-{name}-{part:g}", ups + [("fillet", q, 30, 0, t)],
                 (s.volume, s.side + o.a + o.area(q)),
                 faces=1 + 2 * strips + (0 if gone else 1))


# Fillet and chamfer side by side --------------------------------------------

def chamfers():
    a, b, t, r = 50.0, 30.0, 15.0, 5.0
    corners = [0, 0, 7, a, 0, 7, a, b, 7, 0, b, 7]
    block = ("box", 0, 0, 0, a, b, t)
    o = rectangle(a, b, r)
    for c in (1.0, 4.0, 4.99, 5.0):
        s = Stack(o).line(0, 0, t - c).line(0, c, c)
        case(f"chamfer-rim-c{num(c)}", [block, ("fillet", r, *corners), ("chamfer", c, 25, 0, t)],
             (s.volume, s.side + o.a + o.area(c)), faces=18 if c < r else 18)
    # One upright chamfered where a rounded edge ends on it, in both orders.
    height = lambda y: t - (r - math.sqrt(max(r * r - (r - y) ** 2, 0.0)) if y < r else 0.0)
    whole = 2 * a * b + 2 * (a + b) * t - a * (2 - PI / 2) * r - 2 * r * r * (1 - PI / 4)
    top = ("fillet", r, 30, 0, t)
    for c in (2.0, 5.0, 8.0):
        # The upright first, and then the edge that runs into its chamfer.
        cuts = (r,)
        volume = a * b * t - a * r * r * (1 - PI / 4) - integral(lambda y: (c - y) * height(y), 0, c, cuts)
        end = integral(height, 0, c, cuts)
        turn = math.acos(1 - min(c, r) / r)
        over = integral(lambda s: (c - r * (1 - math.cos(s))) * r, 0, turn) + max(c - r, 0) ** 2 / 2
        area = whole + math.sqrt(2) * end - end - c * (t - r) - c * c / 2 - over
        case(f"chamfer-before-c{num(c)}", [block, ("chamfer", c, 0, 0, 3), top], (volume, area), faces=8)
    for c in (1.0, 2.0, 4.9, 5.0):
        # The round first: its end carries the chamfer on, smoothly, from the
        # upright into the top edge.
        face = lambda d: (b - d) * (t - d) - (1 - PI / 4) * (r - d) ** 2
        run = lambda d: (t - r) + (b - r) + PI / 2 * (r - d)
        volume = face(0) * (a - c) + integral(face, 0, c)
        area = (face(0) + face(c) + math.sqrt(2) * integral(run, 0, c) + (a - c) * run(0)
                + a * b + a * t - c * c)
        case(f"chamfer-after-c{num(c)}", [block, top, ("chamfer", c, 0, 0, 3)], (volume, area), faces=10)


# Drafted boss with rounds ---------------------------------------------------

def bosses():
    """A moulded boss on a plate: drafted, rounded at its foot and its top."""
    pa, pb, t, h = 90.0, 70.0, 8.0, 18.0
    shapes = {
        "round": (disc(12), [("cylinder", 45, 35, t, 0, 0, 1, 12, h)], [(45 + 7.2, 35 + 9.6)], (45 + 7.2, 35 + 9.6), 1),
        "pad": (rectangle(36, 26, 8), None, None, None, 8),
        "block": (rectangle(36, 26), None, None, None, 4),
    }
    x0, y0, x1, y1 = 27.0, 22.0, 63.0, 48.0
    sharp = lines([(x1, y0), (x1, y1), (x0, y1), (x0, y0)])
    for shape, (o, make, walls, spot, count) in shapes.items():
        for degrees in (1.0, 3.0, 10.0):
            for foot, top in ((0, 2), (3, 0), (3, 2), (5, 4)):
                if shape == "block" and foot:
                    continue
                slope = math.tan(math.radians(degrees))
                if shape == "round":
                    steps = list(make)
                else:
                    steps = [("prism", t, h, *sharp)]
                    if shape == "pad":
                        steps.append(("fillet", 8, *(w for x in (x0, x1) for y in (y0, y1)
                                                     for w in (x, y, t + 5))))
                    s = 8 * (1 - math.sqrt(0.5))
                    walls = [(45, y0), (45, y1), (x0, 35), (x1, 35)]
                    if shape == "pad":
                        walls += [(x0 + s, y0 + s), (x1 - s, y0 + s), (x1 - s, y1 - s), (x0 + s, y1 - s)]
                    spot = (45, y0)
                steps = [("box", 0, 0, 0, pa, pb, t)] + steps + [("add",)]
                mid = lambda p, z: lean(p, (45, 35), slope * (z - t), shape, (x0, y0, x1, y1))
                steps.append(("draft", degrees, t, *(w for p in walls for w in (*p, t + h / 2))))
                angle = math.radians(degrees)
                profile = Stack(o)
                # Both rounds: from the plate's plane or the top's, and square
                # to a wall that leans in by the draft.
                lead = foot * math.tan((PI / 2 - angle) / 2)
                rise = lead * math.cos(angle)
                if foot:
                    centre = -lead  # moved outwards from the drafted foot line
                    # The round hangs outside: the outline is its near side.
                    at = lambda s: centre + foot * math.sin(s)
                    turn = PI / 2 - angle
                    profile.volume += integral(lambda s: o.area(at(s)) * foot * math.sin(s), 0, turn)
                    profile.side += integral(lambda s: o.length(at(s)) * foot, 0, turn)
                shut = top * math.tan((PI / 2 - angle) / 2) if top else 0.0
                low, high = (rise if foot else 0.0), h - shut * math.cos(angle)
                profile.line(low * slope, high * slope, high - low)
                last = h * slope
                if top:
                    profile.arc(last + shut, top, angle, PI / 2)
                    last += shut
                hole = o.area(-lead if foot else 0.0)
                volume = pa * pb * t + profile.volume
                area = 2 * pa * pb + 2 * (pa + pb) * t - hole + profile.side + o.area(last)
                if foot:
                    steps.append(("fillet", foot, *spot, t))
                if top:
                    picks = [spot] if shape != "block" else walls
                    steps.append(("fillet", top, *(w for p in picks for w in (*mid(p, t + h), t + h))))
                case(f"boss-{shape}-{num(degrees)}deg-foot{foot}-top{top}", steps, (volume, area),
                     faces=6 + count * (1 + bool(foot) + bool(top)) + 1)


def lean(p, centre, d, shape, bounds):
    """A point of a wall once it has leaned in by d."""
    if shape == "round":
        far = math.dist(p, centre)
        return tuple(c + (v - c) * (far - d) / far for v, c in zip(p, centre))
    x0, y0, x1, y1 = bounds
    nudge = lambda v, low, high: d if v < low + 3 else -d if v > high - 3 else 0.0
    dx, dy = nudge(p[0], x0, x1), nudge(p[1], y0, y1)
    if dx and dy:
        dx, dy = dx * math.sqrt(0.5), dy * math.sqrt(0.5)
    return (p[0] + dx, p[1] + dy)


# Faces that coincide or touch -----------------------------------------------

def coincident():
    w = 20.0
    for tilt in (0, 30):
        s, c = math.sin(math.radians(tilt)), math.cos(math.radians(tilt))
        # The second solid's direction turned about z, so nothing is aligned.
        for r in (10.0, 7.5):
            long = 50.0
            volume = 2 * PI * r * r * long - 16 / 3 * r ** 3
            area = 4 * PI * r * long - 16 * r * r + 4 * PI * r * r
            case(f"touch-crossed-pipes-r{num(r)}-turn{tilt}",
                 [("cylinder", 0, 0, -25, 0, 0, 1, r, long),
                  ("cylinder", -25 * c, -25 * s, 0, c, s, 0, r, long), ("add",)],
                 (volume, area), faces=8)
            for over in (0.0, 5.0):
                tall = 40.0 - over
                case(f"touch-same-pipe-r{num(r)}-over{num(over)}-turn{tilt}",
                     [("cylinder", 0, 0, 0, s, 0, c, r, 20), ("cylinder", s * (20 - over), 0, c * (20 - over), s, 0, c, r, 20),
                      ("add",)],
                     (PI * r * r * tall, 2 * PI * r * tall + 2 * PI * r * r), faces=3)
            case(f"touch-capsule-r{num(r)}-turn{tilt}",
                 [("cylinder", 0, 0, 0, s, 0, c, r, 30), ("ball", 0, 0, 0, r), ("add",),
                  ("ball", 30 * s, 0, 30 * c, r), ("add",)],
                 (PI * r * r * 30 + 4 / 3 * PI * r ** 3, 2 * PI * r * 30 + 4 * PI * r * r), faces=3)
    # A pin as wide as the block it stands in touches all four walls.
    block = ("box", -10, -10, 0, 10, 10, 15)
    case("touch-pin-in-block", [block, ("cylinder", 0, 0, 0, 0, 0, 1, 10, 40), ("add",)],
         (w * w * 15 + PI * 100 * 25, 2 * w * w + 4 * w * 15 + 2 * PI * 10 * 25), faces=8)
    case("touch-pin-on-block", [block, ("cylinder", 0, 0, 15, 0, 0, 1, 10, 25), ("add",)],
         (w * w * 15 + PI * 100 * 25, 2 * w * w + 4 * w * 15 + 2 * PI * 10 * 25), faces=8)
    # Blocks flush on one, two and three sides, laid on and sunk in.
    for name, x, y in (("one", -5, -10), ("two", 0, 0), ("same", -10, -10)):
        for sink in (0, 4):
            wx, wy = (10, 10) if name != "same" else (20, 20)
            faces = {"one": 10, "two": 9, "same": 6}[name]
            v = w * w * 15 + wx * wy * 12
            a = 2 * w * w + 4 * w * 15 + 2 * (wx + wy) * 12
            case(f"touch-flush-{name}-sunk{sink}",
                 [block, ("box", x, y, 15 - sink, x + wx, y + wy, 27), ("add",)], (v, a), faces=faces)
    # Cuts that end just on a face, or run along one.
    case("touch-pocket-to-floor", [block, ("box", -4, -4, 0, 4, 4, 15), ("cut",)],
         (w * w * 15 - 64 * 15, 2 * (w * w - 64) + 4 * w * 15 + 32 * 15), faces=10)
    case("touch-slot-on-side", [block, ("box", -10, -4, 5, 10, 4, 15), ("cut",)],
         (w * w * 15 - 160 * 10, 2 * w * w + 4 * w * 15 - 2 * 80 + 2 * 20 * 10), faces=10)
    case("touch-step", [block, ("box", 0, -10, 5, 10, 10, 15), ("cut",)],
         (w * w * 15 - 2000, 2 * w * w + 4 * w * 15 - 2 * 100), faces=8)
    for q in (4.0, 6.0):
        # A round slot whose sides run on smoothly into flat walls.
        o = 2 * q * 7 + PI * q * q / 2
        case(f"touch-keyway-q{num(q)}",
             [block, ("cylinder", 3 - q, 0, 3, 0, 0, 1, q, 20), ("cut",), ("box", 3 - q, -q, 3, 11, q, 20), ("cut",)],
             (w * w * 15 - (2 * q * (7 + q) + PI * q * q / 2) * 12,
              2 * w * w + 4 * w * 15 - 2 * q * 12 + (2 * (7 + q) + PI * q) * 12), faces=10)


# Moving a face past a fillet ------------------------------------------------

def offsets():
    """The top of a rounded plate moved down: into the round, just to its foot
    and beyond, where the round must vanish."""
    a, b, t, r = 50.0, 30.0, 20.0, 5.0
    for d in (2.5, 4.9, 5.0, 7.0):
        for shape in ("edge", "rim"):
            if shape == "edge":
                steps = [("box", 0, 0, 0, a, b, t), ("fillet", r, 25, 0, t)]
                # y where the round is cut, and the angle turned by then
                up = math.asin(max(r - d, 0) / r)
                y = r - r * math.cos(up)
                h = t - d
                section = b * h - (integral(lambda z: r - math.sqrt(r * r - z * z), 0, r - d) if d < r else 0)
                area = 2 * section + a * (b + (b - y) + h + min(h, t - r) + r * up)
                exact, faces = (section * a, area), 7 if d < r else 6
            else:
                o = rectangle(a, b, r)
                steps = [("box", 0, 0, 0, a, b, t), ("fillet", r, 0, 0, 7, a, 0, 7, a, b, 7, 0, b, 7),
                         ("fillet", r, 25, 0, t)]
                s = Stack(o).line(0, 0, min(t - d, t - r))
                last = 0.0
                if d < r:
                    up = math.asin((r - d) / r)
                    s.arc(r, r, 0, up)
                    last = r - r * math.cos(up)
                exact, faces = (s.volume, s.side + o.a + o.area(last)), 18 if d < r else 10
            case(f"offset-{shape}-down{num(d)}", steps + [("offset", -d, 25, 15, t)], exact, faces=faces)


# Turned profiles that touch the axis ----------------------------------------

def turned():
    """Each profile is lines and arcs in (x, z), run anticlockwise, with a
    side or a corner on the axis."""
    q = 6.0
    k = math.sqrt(0.5)
    shapes = {
        "cone": [(8, 0), (0, 12), (0, 0)],
        "spindle": [(0, -9), (7, 0), (0, 14)],
        "dome": [(q, 0), ("arc", 0, q, 0, 0, "left"), (0, 0)],
        "ball": [(0, -q), ("arc", 0, q, 0, 0, "left")],
        "pawn": [(9, 0), (9, 3), (4, 5), (4, 12), ("arc", 0, 16, 0, 12, "left"), (0, 0)],
        "plug": [(0, 2), (5, 0), (9, 0), (9, 8), (5, 8), (0, 11)],
        "bowl": [(0, 0), (5, 0), (10, 10), ("arc", 0, 5, 0, 20 - 3.75 * 0, "right")],
    }
    # The bowl's hollow is an arc about the axis through (10, 10) and (0, 5).
    zc = (100 + 100 - 25) / 10.0
    shapes["bowl"][-1] = ("arc", 0, 5, 0, zc, "right")
    for name, sides in shapes.items():
        for degrees in (360.0, 180.0, 75.0):
            turn = math.radians(degrees)
            volume = swept = plane = 0.0
            before = sides[-1][1:3] if sides[-1][0] == "arc" else sides[-1]
            out, count, onaxis = [], 0, 0
            for side in sides:
                x0, z0 = before
                if side[0] == "arc":
                    _, x1, z1, cx, cz, way = side
                    radius = math.dist((x0, z0), (cx, cz))
                    start = math.atan2(z0 - cz, x0 - cx)
                    sweep = (math.atan2(z1 - cz, x1 - cx) - start) % (2 * PI)
                    if way == "right":
                        sweep -= 2 * PI
                    x = lambda s: cx + radius * math.cos(start + s * sweep)
                    z = lambda s: cz + radius * math.sin(start + s * sweep)
                    dz = lambda s: radius * sweep * math.cos(start + s * sweep)
                    dx = lambda s: -radius * sweep * math.sin(start + s * sweep)
                    out += ["A", x1, z1, cx, cz, way]
                else:
                    x1, z1 = side
                    x, z = (lambda s: x0 + s * (x1 - x0)), (lambda s: z0 + s * (z1 - z0))
                    dx, dz = (lambda s: x1 - x0), (lambda s: z1 - z0)
                    out += ["L", x1, z1]
                volume += integral(lambda s: x(s) ** 2 / 2 * dz(s), 0, 1)
                swept += integral(lambda s: x(s) * math.hypot(dx(s), dz(s)), 0, 1)
                plane += integral(lambda s: x(s) * dz(s), 0, 1)
                axis = abs(x0) < 1e-12 and abs(x1) < 1e-12 and side[0] != "arc"
                count, onaxis = count + (not axis), onaxis + axis
                before = (x1, z1)
            whole = degrees == 360
            case(f"spin-{name}-{num(degrees)}", [("spin", degrees, *out)],
                 (volume * turn, swept * turn + (0 if whole else 2 * plane)), faces=count + (0 if whole else 2))


# Bent sheet -----------------------------------------------------------------

def bent():
    """A bent sheet made the way it is without a sheet-metal tool: a sharp bend,
    then the inside and outside edges rounded r and r + t."""
    wide = 40.0
    for t in (1.0, 2.0):
        for r in (0.5, 2.0, 6.0):
            for degrees in (90.0, 60.0, 135.0):
                turn = math.radians(degrees)
                one, two = 30.0, 25.0  # along the outside, to the sharp corner
                c, s = math.cos(turn), math.sin(turn)
                tip = (one + two * c, two * s)
                left = (-s, c)
                tan = math.tan(turn / 2)
                inner = (one - t * tan, t)
                points = [(one, 0), tip, (tip[0] + t * left[0], tip[1] + t * left[1]), inner, (0, t), (0, 0)]
                flat = one + two - 2 * (r + t) * tan
                section = t * (flat + turn * (r + t / 2))
                edge = 2 * flat + 2 * t + turn * (2 * r + t)
                for order in ("in-first", "out-first"):
                    pair = [("fillet", r, *inner, 7), ("fillet", r + t, one, 0, 7)]
                    steps = [("prism", 0, wide, *lines(points))] + (pair if order == "in-first" else pair[::-1])
                    volume, area, faces = section * wide, edge * wide + 2 * section, 10
                    if t == 2.0 and order == "in-first":
                        # A hole in each half, and a relief notch by the bend.
                        q = 3.0
                        steps += [("cylinder", 8, -5, wide / 2, 0, 1, 0, q, 12), ("cut",)]
                        volume -= PI * q * q * t
                        area += 2 * PI * q * t - 2 * PI * q * q
                        faces += 1
                    case(f"bend-t{num(t)}-r{num(r)}-{num(degrees)}deg-{order}", steps, (volume, area), faces=faces)


# Fillets whose radius changes -----------------------------------------------

def varied():
    """A straight edge whose round grows along it. Kernels follow one of two
    rules: a true arc of the stated radius in every plane square to the edge,
    or the surface a growing ball sweeps, a cone. Both are given."""
    a, b, t = 60.0, 30.0, 25.0
    for r0, r1 in ((1.0, 3.0), (2.0, 8.0), (0.5, 12.0), (0.1, 6.0), (0.01, 6.0), (3.0, 3.5)):
        k = (r1 - r0) / a
        squares = (r0 * r0 + r0 * r1 + r1 * r1) / 3 * a
        out = []
        # In a plane square to the edge, sizes grow in proportion to the
        # radius: find the gone area, the arc, the contacts and the strip.
        for cone in (False, True):
            if not cone:
                gone, reach, arc = 1 - PI / 4, 1.0, PI / 2
                # |dS/du x dS/dx| for S = (x, R - R cos u, R - R sin u), R = kx
                strip = integral(lambda u: math.hypot(1, k * (1 - math.cos(u) - math.sin(u))) if True else 0, 0, PI / 2)
            else:
                # Ball at (x, kx, kx), radius kx; its envelope through x = 1.
                gone, reach, arc, strip = cone_section(k)
            whole = 2 * (a * b + b * t + a * t)
            lost = 2 * reach * (r0 + r1) / 2 * a  # off the two flat faces
            ends = gone * (r0 * r0 + r1 * r1)
            out.append((a * b * t - gone * squares, whole - lost - ends + strip * (r0 + r1) / 2 * a))
        case(f"vary-{num(r0)}-to-{num(r1)}", [("box", 0, 0, 0, a, b, t), ("vary", r0, r1, 0, 0, t, 30, 0, t)],
             *out, faces=7)


def cone_section(k):
    """The cone round balls at (s, ks, ks) of radius ks, cut by x = 1: the area
    between it and the two planes, where it touches them, the length of its
    section and its area for each unit of radius and of length."""
    # The ball touches the envelope where the normal n has n . (1, k, k) = -k
    # for n towards the planes: contact = centre + ks n.
    root = math.sqrt(1 + 2 * k * k)
    axis = (1 / root, k / root, k / root)
    e1 = (0.0, math.sqrt(0.5), -math.sqrt(0.5))
    e2 = (axis[1] * e1[2] - axis[2] * e1[1], axis[2] * e1[0] - axis[0] * e1[2], axis[0] * e1[1] - axis[1] * e1[0])
    sin, cos = -k / root, math.sqrt(1 - (k / root) ** 2)
    if e2[1] > 0:
        e2 = tuple(-v for v in e2)
    normal = lambda u: tuple(sin * axis[i] + cos * (math.sin(u) * e1[i] + math.cos(u) * e2[i]) for i in range(3))

    def through(u):
        n = normal(u)
        s = 1 / (1 + k * n[0])
        return (k * s * (1 + n[1]), k * s * (1 + n[2]))

    # It meets y = 0 where n = (0, -1, 0).
    edge = math.atan2(sum(-e1[1] if i == 1 else 0 for i in range(3)), sum(-e2[1] if i == 1 else 0 for i in range(3)))
    y0, z0 = through(edge)
    assert abs(y0) < 1e-13 * 1 + 1e-15, (y0, z0)
    d = 1e-5
    slope = lambda u: tuple((through(u + d)[i] - through(u - d)[i]) / (2 * d) for i in (0, 1))
    low, high = -abs(edge), abs(edge)
    area = abs(integral(lambda u: 0.5 * (through(u)[0] * slope(u)[1] - through(u)[1] * slope(u)[0]), low, high))
    length = integral(lambda u: math.hypot(*slope(u)), low, high)
    # A cone's area up to x = 1 from its tip: half the cross product of a
    # ruling and the way round.
    def patch(u):
        p, v = (1.0, *through(u)), (0.0, *slope(u))
        cross = (p[1] * v[2] - p[2] * v[1], p[2] * v[0] - p[0] * v[2], p[0] * v[1] - p[1] * v[0])
        return 0.5 * math.sqrt(sum(x * x for x in cross))
    whole = integral(patch, low, high)
    return area / k ** 2, z0 / k, length / k, 2 * whole / k


# A thread --------------------------------------------------------------------

def threads():
    """A ball-screw groove: a circle swept along a helix, square to it, and cut
    from a rod or joined to it. Under the screw motion nothing changes, so a
    turn of the groove holds the same volume wherever it is cut off."""
    for radius, pitch, rho in ((10.0, 5.0, 1.5), (10.0, 4.0, 1.9), (6.0, 6.0, 1.0), (4.0, 3.0, 1.2), (20.0, 2.0, 0.5)):
        lead = pitch / (2 * PI)
        speed = math.hypot(radius, lead)
        bend = radius / speed ** 2
        # The section's axes at the helix point (radius, 0, 0): inwards along
        # the normal, and along the binormal (0, -lead, radius) / speed.
        def spot(q, a):
            n, b = q * math.cos(a), q * math.sin(a)
            return radius - n, -b * lead / speed, b * radius / speed
        def beyond(q, a):
            x, y, _ = spot(q, a)
            return math.hypot(x, y) - radius
        # The section meets the rod's wall at +-edge, measured from inwards.
        def meets(q):
            low, high = 0.0, PI
            for _ in range(80):
                mid = (low + high) / 2
                low, high = (mid, high) if beyond(q, mid) < 0 else (low, mid)
            return low
        # Of a ring of the section the part within the edge is in the rod.
        ring = lambda q, a: 2 * q * (a - bend * q * math.sin(a))
        inside = integral(lambda q: ring(q, meets(q)), 0, rho)
        edge = meets(rho)
        wall = 2 * rho * (edge - bend * rho * math.sin(edge))
        x, y, z = spot(rho, edge)
        wide = 2 * (z - lead * math.atan2(y, x))
        whole, around = PI * rho * rho, 2 * PI * rho
        high = 6 * pitch
        # Per unit of height: how much helix there is.
        run = 2 * PI * speed / pitch
        for kind in ("cut", "add"):
            part = inside if kind == "cut" else whole - inside
            sign = -1 if kind == "cut" else 1
            skin = wall if kind == "cut" else around - wall
            volume = high * (PI * radius ** 2 + sign * part * run)
            area = (high * (2 * PI * radius * (1 - wide / pitch) + skin * run)
                    + 2 * (PI * radius ** 2 + sign * part * run))
            rod = ("cylinder", 0, 0, 0, 0, 0, 1, radius, high)
            coil = ("coil", radius, pitch, rho, -pitch, 8)
            if kind == "cut":
                steps = [rod, coil, ("cut",)]
            else:
                # Joined on, and trimmed level with the rod's ends.
                far = radius + 3 * rho
                steps = [("cylinder", 0, 0, -2 * pitch, 0, 0, 1, radius, high + 4 * pitch), coil, ("add",),
                         ("box", -far, -far, 0, far, far, high), ("common",)]
            case(f"thread-{kind}-R{num(radius)}-p{num(pitch)}-r{num(rho)}", steps, (volume, area), faces=4)


def main():
    for family in (shells, holes, consumed, chamfers, bosses, coincident, offsets, turned, bent, varied, threads):
        family()
    text = KEY + "\n" + "\n\n".join(CASES) + "\n"
    path = HERE / "classic_cases.txt"
    if "--check" in sys.argv:
        sys.exit(0 if path.read_text() == text else "classic_cases.txt is out of date")
    path.write_text(text)
    counts = {}
    for c in CASES:
        kind = c.split()[1].split("-")[0]
        counts[kind] = counts.get(kind, 0) + 1
    print(len(CASES), counts)


if __name__ == "__main__":
    main()
