"""Offline differential tests. Replay using --seed S --start I --count 1."""
import argparse
from collections import Counter
import json
from math import cos, dist, isclose, sin
from pathlib import Path
from random import Random
import subprocess

from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Line
import occt as o

KINDS = ("breakout", "boss", "common", "fuse", "cross", "round", "plate", "rim")


def generate(seed, index, stress):
    kind = KINDS[index % len(KINDS)]
    rng = Random(f"{seed}/{index}")
    u = rng.uniform
    w, d, h = u(50, 140), u(38, 95), u(7, 28)
    x, y = u(-.22, .22)*w, u(-.22, .22)*d
    q = u(.25, .8)
    if kind == "breakout":
        r = u(.05, .19)*min(w, d)
        # Straddle the transition from a bore to an open scallop.
        x = w/2-r + rng.choice((-1, 1))*r*10**u(-3, -.2)
    elif kind == "boss":
        r = u(.09, .24)*min(w, d)
    elif kind in ("common", "fuse"):
        r, q = 0., u(-1.5, 1.5)
    elif kind == "cross":
        r = u(.07, .4)*min(h, w/2, d/2)
    elif kind == "plate":
        r, q = u(.04, .28)*min(w, d), u(.08, .24)
    else:
        r = u(.04, .485)*h
    if stress:
        # Approach limiting configurations while keeping a finite
        # separation above the modelling tolerance in both kernels.
        gap = 10**u(-4, -2)  # millimetres
        if kind == "breakout":
            x = w/2-r+rng.choice((-gap, gap))
        elif kind == "boss":
            q = 1-gap/r
        elif kind in ("common", "fuse"):
            q = rng.choice((-1, 1))*gap/w
            x, y = w/8, d/10
        elif kind == "cross":
            r = h/2-gap
            x, y = 0., 0.
        elif kind == "plate":
            r = min(w, d)/2-gap
        else:
            r = h/2-gap
    return kind, [w, d, h, r, x, y, q]


def reference(kind, args):
    w, d, h, r, x, y, q = args
    blank = o.BRepPrimAPI_MakeBox(o.gp_Pnt(-w/2, -d/2, 0), w, d, h).Shape()

    def cylinder(start, axis, radius, height):
        frame = o.gp_Ax2(o.gp_Pnt(*start), o.gp_Dir(*axis))
        return o.BRepPrimAPI_MakeCylinder(frame, radius, height).Shape()

    def bore(radius):
        return cylinder((x, y, -h), (0, 0, 1), radius, 4*h)

    def apply(op, a, b):
        maker = op(a, b)
        if not maker.IsDone():
            raise ValueError("Boolean failed")
        return maker.Shape()

    cut = o.BRepAlgoAPI_Cut
    if kind == "breakout":
        return apply(cut, blank, bore(r))
    if kind == "boss":
        post = cylinder((x, y, .9*h), (0, 0, 1), r, h)
        return apply(cut, apply(o.BRepAlgoAPI_Fuse, blank, post), bore(r*q))
    if kind in ("common", "fuse"):
        a, b = w*.75, d*.8
        p = o.gp_Pnt(x-(a*cos(q)-b*sin(q))/2, y-(a*sin(q)+b*cos(q))/2, .2*h)
        frame = o.gp_Ax2(p, o.gp_Dir(0, 0, 1), o.gp_Dir(cos(q), sin(q), 0))
        tool = o.BRepPrimAPI_MakeBox(frame, a, b, 1.2*h).Shape()
        return apply(o.BRepAlgoAPI_Common if kind == "common" else o.BRepAlgoAPI_Fuse, blank, tool)
    if kind == "cross":
        a = cylinder((-w, y, h/2), (1, 0, 0), r, 2*w)
        b = cylinder((x, -d, h/2), (0, 1, 0), r, 2*d)
        return apply(cut, apply(cut, blank, a), b)
    if kind == "rim":
        blank = o.BRepPrimAPI_MakeCylinder(w/2, h).Shape()
    maker = o.BRepFilletAPI_MakeFillet(blank)
    edges = o.entities(blank, o.TopAbs_EDGE)
    selected = 0
    for i in range(1, edges.Extent()+1):
        edge = o.TopoDS.Edge(edges.FindKey(i))
        c = BRepAdaptor_Curve(edge)
        upright = c.GetType() == GeomAbs_Line and abs(c.Line().Direction().Z()) > 1-1e-10
        if (kind == "round" or (kind == "plate" and upright)
                or (kind == "rim" and c.GetType() == GeomAbs_Circle)):
            maker.Add(r, edge)
            selected += 1
    if selected != {"round": 12, "plate": 4, "rim": 2}[kind]:
        raise ValueError("unexpected fillet selection")
    maker.Build()
    if not maker.IsDone():
        raise ValueError("fillet failed")
    result = maker.Shape()
    return apply(cut, result, bore(h*q)) if kind == "plate" else result


def clipped(params):
    """Check a disputed intersection independently as an extruded polygon."""
    w, d, h, _, x, y, q = params
    a, b = w*.375, d*.4
    poly = [(x+i*cos(q)-j*sin(q), y+i*sin(q)+j*cos(q))
            for i, j in [(-a, -b), (a, -b), (a, b), (-a, b)]]
    for i, limit in [(0, w/2), (1, d/2)]:
        for sign in (1, -1):
            out = []
            for p, r in zip(poly, poly[1:]+poly[:1]):
                u, v = sign*p[i]-limit, sign*r[i]-limit
                if u <= 0:
                    out.append(p)
                if (u > 0) != (v > 0):
                    out.append(tuple(s+(t-s)*u/(u-v) for s, t in zip(p, r)))
            poly = out
    twice = mx = my = perim = 0.
    for p, r in zip(poly, poly[1:]+poly[:1]):
        cross = p[0]*r[1]-r[0]*p[1]
        twice += cross
        mx += (p[0]+r[0])*cross
        my += (p[1]+r[1])*cross
        perim += dist(p, r)
    return [twice*.4*h*1e-9, (twice+perim*.8*h)*1e-6,
            mx/(3*twice)*1e-3, my/(3*twice)*1e-3, .0006*h]


def compare(exe, kind, params):
    errors = {}
    try:
        p = subprocess.run([exe, kind, *map(str, params)], capture_output=True, text=True, timeout=15)
        if p.returncode:
            raise ValueError(f"exit {p.returncode} {p.stderr[-500:]}")
        actual = list(map(float, p.stdout.split()))
        if len(actual) != 5:
            raise ValueError("missing properties")
    except (ValueError, subprocess.TimeoutExpired) as exc:
        errors["openkernel"] = str(exc)
    try:
        valid, values = o.measure(reference(kind, params))
        if not valid:
            raise ValueError("invalid solid")
        expected = values[3:8]
    except Exception as exc:
        errors["occt"] = str(exc)
    if errors:
        return errors
    if (not all(isclose(a, b, rel_tol=1e-7, abs_tol=1e-13)
                for a, b in zip(actual[:2], expected[:2]))
            or not dist(actual[2:], expected[2:]) <= 1e-8):
        mismatch = {"openkernel": actual, "occt": expected}
        if kind == "common":
            mismatch["polygon"] = clipped(params)
        return {"mismatch": mismatch}
    return {}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--seed", type=int, default=777)
    parser.add_argument("--start", type=int, default=0)
    parser.add_argument("--count", type=int, default=128)
    parser.add_argument("--stress", action="store_true", help="sample near feature limits")
    args = parser.parse_args()
    if args.start < 0 or args.count < 1 or not args.exe.is_file():
        parser.error("expected an executable, nonnegative start and positive count")
    passed, failed = Counter(), Counter()
    for i in range(args.start, args.start+args.count):
        kind, params = generate(args.seed, i, args.stress)
        errors = compare(args.exe.resolve(), kind, params)
        if errors:
            failed[kind] += 1
            print(json.dumps(dict(seed=args.seed, stress=args.stress, index=i, kind=kind, params=params,
                                  errors=errors)), flush=True)
        else:
            passed[kind] += 1
    print(json.dumps(dict(seed=args.seed, stress=args.stress, start=args.start, count=args.count,
                          passed=passed, failed=failed)))
    raise SystemExit(int(bool(failed)))


if __name__ == "__main__":
    main()
