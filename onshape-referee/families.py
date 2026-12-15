"""Generate temporary native operations directly from synthetic fuzz parameters (mm)."""

from math import cos, hypot, sin, sqrt, tau
import json
from pathlib import Path

import part_fuzz as fuzz


def recipe(k, args):
    """Postfix primitives and operations for the interpreter in families.fs.

    Shapes push one result. Shell, transform and edge features act on the
    top solid. Each Boolean replaces two operands with its result set.
    """
    w, d, h, r, x, y, q = args
    R = w / 2
    ops = []
    add = ops.append

    def box(a, b, z, length, t, g):
        add([1, a, b, z, a + length, b + t, z + g])

    def plate(g=h):
        box(-R, -d / 2, 0, w, d, g)

    def rod(a, b, z, s, g):
        add([2, a, b, z, a, b, z + g, s])

    def cone(a, b, z, u, v, g):
        add([3, a, b, z, z + g, u, v])

    def ball(a=0, b=0, z=0, s=R):
        add([4, a, b, z, s])

    def cut():
        add([10])

    def join():
        add([11])

    def common():
        add([12])

    def drill(a=x, b=y, s=r):
        rod(a, b, -h, s, 4 * h)
        cut()

    def plane(z, u, v, c=1):
        # A finite circular half-space with its base at the cutting plane.
        length = 5 * max(w, d) * c
        add([2, 0, 0, z, -length * u, -length * v, z + length, abs(length)])
        cut()

    def incline(a, b, s):
        add([2, a - w * s, b, -w, a + 3 * w * s, b, 3 * w, r])
        cut()

    if k in ("common", "fuse"):
        plate()
        box(x - 0.375 * w, y - 0.4 * d, 0.2 * h, 0.75 * w, 0.8 * d, 1.2 * h)
        add([5, x, y, q])
        common() if k == "common" else join()
    elif k == "breakout":
        plate()
        drill()
    elif k == "boss":
        plate()
        rod(x, y, 0.9 * h, r, h)
        join()
        drill(x, y, r * q)
    elif k == "cross":
        plate()
        add([2, -w, y, h / 2, w, y, h / 2, r])
        cut()
        add([2, x, -d, h / 2, x, d, h / 2, r])
        cut()
    elif k in ("round", "plate", "rim", "hub", "bevel"):
        if k in ("rim", "hub"):
            rod(0, 0, 0, R, h)
        else:
            plate()
        add([7 if k in ("bevel", "hub") else 6, r, int(k in ("bevel", "plate"))])
        if k == "plate":
            drill(x, y, h * q)
    elif k in ("tray", "cup"):
        if k == "tray":
            plate()
        else:
            rod(0, 0, 0, R, h)
        add([0, h, r])
    elif k in ("counterbore", "countersink"):
        plate()
        for a in (-x, x):
            rod(a, 0, -h, q * r, 3 * h)
            if k == "counterbore":
                rod(a, 0, y, r, h)
            else:
                length = (h - y) / (1 - q)
                cone(a, 0, h - length, 0, r * 1.1, length * 1.1)
            join()
        join()
        cut()
    elif k in ("flange", "overlap"):
        n = 6 if k == "flange" else 2
        if n == 6:
            rod(0, 0, 0, R, h)
            drill(0, 0, y)
        else:
            plate()
        for i in range(n):
            t = tau * i / n + q
            drill(x * cos(t), x * sin(t))
    elif k == "socket":
        plate()
        box(x - 0.3 * w, y - 0.3 * d, h * q, 0.6 * w, 0.6 * d, h)
        add([6, r, 1])
        cut()
    elif k == "reducer":
        cone(0, 0, 0, x, r, h)
        drill(0, 0, y)
    elif k == "slant":
        plate()
        incline(x, y, q)
    elif k == "dish":
        plate()
        ball(x, y, h, r)
        cut()
    elif k in ("eccentric", "miter", "gasket"):
        rod(0, 0, 0, R, 2 * h if k == "miter" else h)
        if k == "miter":
            plane(h, -q, 0)
        if k == "gasket":
            drill(0, 0, 0.2 * w)
            for _ in range(4):
                drill(x, y)
                x, y = -y, x
        else:
            drill()
    elif k == "register":
        plate()
        drill()
        rod(0, 0, q * h, 0.32 * min(w, d), h)
        cut()
    elif k == "link":
        plate()
        for sign in (-1, 1):
            rod(sign * R, 0, 0, d / 2, h)
            join()
            drill(sign * (R + x), sign * y)
    elif k == "nozzle":
        cone(0, 0, 0, R, R + 0.05 * h, h)
        drill()
    elif k == "standpipe":
        top = 0.22 * min(w, d)
        plate(0.16 * h)
        cone(0, 0, 0.16 * h, top + 0.04 * h * 0.84 / 0.92, top, 0.84 * h)
        join()
        drill()
    elif k == "button":
        rod(0, 0, 0, R, h)
        cone(0, 0, 0.2 * h, 0.4 * w, 0.4 * w + 0.024 * h, 0.8 * h)
        rod(x, y, 0.2 * h, r, 0.65 * h)
        cut()
        cut()
    elif k in ("shim", "seat"):
        rod(0, 0, 0, R, 2 * w)
        f = q / hypot(x, y)
        plane(0.65 * w + h, x * (f + 2 / w), y * (f + 2 / w))
        plane(0.65 * w, x * f, y * f, -1)
        if k == "seat":
            incline(0, 0, 0)
    elif k == "riser":
        plate(2 * h)
        incline(x, y, 0)
        plane(h, q, 0)
    elif k == "stand":
        plate(y)
        rod(0, 0, 0, x, 2 * w)
        plane(h, q, 0)
        join()
        incline(0, 0, 0)
    elif k == "splay":
        plate()
        incline(x, y, q)
        incline(-x, y, -q)
    elif k == "perfs":
        plate()
        for i in range(4):
            incline(x, (i - 1.5) * y, q)
    elif k in ("hood", "funnel"):
        cone(0, 0, 0, x, x + 0.04 * w, w)
        if k == "funnel":
            incline(0, 0, 0)
        plane(h, q, 0)
    elif k in ("coin", "dimple", "stud"):
        if k == "coin":
            rod(0, 0, 0, R, h)
        else:
            plate()
        for _ in range(4 if k == "coin" else 1):
            ball(x, y, h + r * (1 - q), r)
            join() if k == "stud" else cut()
            x, y = -y, x
    elif k in ("flats", "ballseat", "balljoint", "crown", "race", "shade", "optic", "scallop"):
        ball()
        b = R - h
        side = -1 if k in ("flats", "ballseat", "balljoint") else 1
        if side == -1:
            plane(0.8 * R, 0, 0)

        def cap(z, sign=1):
            add([2, *[v * z for v in n], *[v * (z + sign * 2 * w) for v in n], w])
            cut()

        n = (x / R, y / R, side * q)
        if k in ("optic", "scallop", "ballseat", "balljoint"):
            length = b + sqrt(r * r - R * R + b * b)
            ball(*(v * length for v in n), r)
            if k == "optic":
                common()
            elif k == "balljoint":
                join()
            else:
                cut()
        elif k == "crown":
            cap(b, -1)
        else:
            cap(b)
            if k != "flats":
                cap(-0.28 * R, -1)
            if k == "shade":
                ball(s=r)
                cut()
    elif k == "cap":
        cone(0, 0, 0, r, r + x, h)
        cone(0, 0, y, r - y + x * y / h, r - y + x, h - y)
        cut()
    elif k == "keyway":
        rod(0, 0, 0, R, h)
        drill(0, 0, r)
        box(0, -y, -h, x, 2 * y, 3 * h)
        cut()
    elif k == "seal":
        rod(0, 0, 0, R, h)
        rod(0, 0, y, x, h)
        drill(0, 0, r)
        cut()
        drill(0, 0, r * q)
        for a in (-0.41 * w, 0.41 * w):
            drill(a, 0, 0.04 * w)
    elif k == "posts":
        plate(y)
        for a in (-w / 4, w / 4):
            cone(a, 0, y, r + (x - r) * y / (2 * h - y), x, h - y)
            join()
            drill(a, 0, q * x)
    elif k == "ribs":
        plate()
        box(-R + r, -d / 2 + r, r, w - 2 * r, d - 2 * r, h)
        cut()
        for a in (-w / 5, w / 5):
            box(a - x / 2, -d / 2 + r / 2, r / 2, x, d - r, y - r / 2)
            join()
    elif k == "jaws":
        plate()
        for a in (-x, x):
            drill(a, 0, r)
        for b in (-d / 4, d / 4):
            drill(0, b, y)
    elif k == "tslot":
        plate()
        box(-x / 2, -d, y, x, 2 * d, 0.4 * h)
        box(-r / 2, -d, y + 0.2 * h, r, 2 * d, h)
        join()
        cut()
        for a in (-0.38 * w, 0.38 * w):
            drill(a, 0, 0.04 * w)
    elif k == "vents":
        plate()
        for b in (-y, 0, y):
            add(
                [
                    8,
                    3 * h,
                    [
                        [-x, b - r, x, b - r],
                        [x, b - r, x, b + r, x + r, b],
                        [x, b + r, -x, b + r],
                        [-x, b + r, -x, b - r, -x - r, b],
                    ],
                    -h,
                ]
            )
        join()
        join()
        cut()
    elif k in ("angle", "channel", "zclip", "latch"):
        t = x
        b = R
        v = r + t
        a = b - v
        path = [(-a, t), (-b + t, v, -a, v), (-b + t, h), (-b, h), (-b, v), (-a, 0, -a, v)]
        if k == "angle":
            path += [(b, 0), (b, t)]
        if k == "channel":
            path += [(a, 0), (b, v, a, v), (b, h), (b - t, h), (b - t, v), (a, t, a, v)]
        if k == "zclip":
            path += [(a, 0), (b - t, -r, a, -r), (b - t, -h), (b, -h), (b, -r), (a, t, a, -r)]
        if k == "latch":
            path = [(0, 0), (w, 0), (w, h * q), (w - x, h), (w - x, r), (0, r)]
        segments = []
        for (u, z, *_), (p, j, *center) in zip(path, path[1:] + path[:1]):
            seg = [u, z, p, j]
            if center:
                m, n = center
                seg.extend([m + (u + p - 2 * m) / sqrt(2), n + (z + j - 2 * n) / sqrt(2)])
            segments.append(seg)
        add([8, d, segments])
        if k == "latch":
            drill(y, 0, 0.14 * d)
        else:
            for pos in (-d / 4, d / 4):
                drill(-a + y, pos, t * (1 + q))
    elif k in ("barrel", "slice"):
        pts = [
            [r, 0, 0],
            [r + x, 0, h / 2 + y],
            [r, 0, h],
            [r / 2, 0, h],
            [0, 0, h],
            [0, 0, h / 2],
            [0, 0, 0],
            [r / 2, 0, 0],
            [r, 0, 0],
        ]
        add([9, 1, h, pts, q])
        if k == "slice":
            box(-2 * r, -2 * r, -h, 4 * r, 4 * r, 1.5 * h)
            common()
    elif k in ("lobed", "pierced"):
        pts = []
        for i in range(12):
            t = tau * i / 12
            s = r * (1 + q * cos(3 * t))
            pts.append([s * cos(t), s * sin(t), 0])
        add([9, 0, h, pts])
        if k == "pierced":
            drill(x, y, r / 4)
    else:
        raise ValueError(k)
    return ops


def encode(data):
    if isinstance(data, list):
        return "[" + ",".join(map(encode, data)) + "]"
    return format(data, ".22f").rstrip("0").rstrip(".")


def write(out, rows):
    commands = [recipe(row["kind"], row["args"]) for row in rows]
    template = Path(__file__).with_suffix(".fs").read_text()
    profiles = any(op[0] in (8, 9) for commands_i in commands for op in commands_i)
    extra = Path(__file__).with_name("profiles.fs").read_text() if profiles else ""
    script = template.replace("INPUT", encode(commands)).replace(
        "                EXTRA", extra.rstrip()
    )
    out.with_suffix(".fs").write_text(script)
    out.with_suffix(".input").write_text(json.dumps(rows))


def generate(suite, seed, stress):
    for i in range(3 if suite == "contact" else len(fuzz.SUITES[suite])):
        kind, args = fuzz.generate(seed, i, stress, suite)
        yield dict(suite=suite, seed=seed, index=i, stress=stress, kind=kind, args=args)


GROUPS = [
    ("classic", "machined"),
    ("extended", "production", "contact"),
    ("clearance", "oblique"),
    ("spherical", "opposed"),
]
SEEDS = [1, 42, 777, 2026, 9001]


def groups():
    for seed in SEEDS:
        for j, suites in enumerate(GROUPS):
            rows = [
                row
                for suite in suites
                for stress in [False, True]
                for row in generate(suite, seed, stress)
            ]
            yield f"f{seed}_{j}", rows


def holdout():
    kinds = {"common", "fuse", "counterbore", "tslot", "seal", "boss", "ribs", "vents"}
    return [
        r
        for seed in (31415, 65537)
        for suite in ("classic", "machined", "production")
        for stress in (False, True)
        for r in generate(suite, seed, stress)
        if r["kind"] in kinds
    ]


if __name__ == "__main__":
    folder = Path(".referee/family-scripts")
    folder.mkdir(parents=True, exist_ok=True)
    for name, rows in groups():
        write(folder / name, rows)
    write(folder / "holdout", holdout())
