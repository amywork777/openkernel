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
import production
import clearance
import oblique
import spherical

KINDS = ("breakout", "boss", "common", "fuse", "cross", "round", "plate", "rim")


EXTRA = ("tray", "cup", "bevel", "hub", "barrel", "slice", "lobed", "pierced")


MACHINED = ("counterbore", "countersink", "flange", "overlap", "socket", "reducer", "slant", "dish")
SUITES = {"classic": KINDS, "extended": EXTRA, "machined": MACHINED,
          "production": production.KINDS, "contact": ("jaws",), "clearance": clearance.KINDS,
          "oblique": oblique.KINDS, "spherical": spherical.KINDS,
          "opposed": spherical.OPPOSED}


def generate(seed, index, stress, suite="classic"):
    kinds = SUITES[suite]
    kind = kinds[index % len(kinds)]
    # Hold all other dimensions and the gap constant for each triplet.
    stream = index//3 if suite == "contact" else index
    rng = Random(f"{seed}/{stream}")
    u = rng.uniform
    w, d, h = u(50, 140), u(38, 95), u(7, 28)
    x, y = u(-.22, .22)*w, u(-.22, .22)*d
    q = u(.25, .8)
    if suite == "contact":
        r = min(w, d)*u(.12, .28)
        step = 10**u(-4.5, -2) if stress else r*q
        x = w/2+r+(1-index%3)*step
        return kind, [w, d, h, r, x, .05*min(w, d), q]
    if kind in spherical.ALL:
        return kind, spherical.dimensions(kind, w, d, h, q, rng, stress)
    if kind in oblique.KINDS:
        return kind, oblique.dimensions(kind, w, d, h, q, rng, stress)
    if kind in clearance.KINDS:
        return kind, clearance.dimensions(kind, w, d, h, q, rng, stress)
    if kind in production.KINDS:
        return kind, production.dimensions(kind, w, d, h, q, rng, stress)
    if kind in MACHINED:
        gap = 10**u(-4, -2)
        r = u(.075, .14)*min(w, d)
        if kind in ("counterbore", "countersink"):
            x, y = w*u(.19, .29), gap if stress else h*u(.1, .9)
        elif kind == "flange":
            x, r = .32*w, w*u(.04, .10)
            y = x-r-(gap if stress else w*u(.02, .10))
        elif kind == "overlap":
            x = r-gap if stress else q*r
        elif kind == "socket":
            r = min(w, d)*.3 - gap if stress else r
            x, y = w*u(-.08, .08), d*u(-.08, .08)
        elif kind == "reducer":
            r, x = w*.23, w*.35
            y = r-gap if stress else q*r
        elif kind == "slant":
            q = u(.1, .55)
            x = w/2-r*(1+q*q)**.5-h*q-gap if stress else -h*q/2
        else:
            h = min(h, .4*d, .4*w)
            r = h-gap if stress else q*h
            x, y = 0., 0.
        return kind, [w, d, h, r, x, y, q]
    if kind in EXTRA:
        gap = 10**u(-4, -2)
        if kind in ("tray", "cup"):
            # A deep open recess or one just shy of a solid blank.
            limit = min(h, w/2, d/2 if kind == "tray" else h)
            r = limit-gap if stress else limit*u(.04, .75)
        elif kind in ("bevel", "hub"):
            limit = min(w, d)/2 if kind == "bevel" else h/2
            r = limit-gap if stress else limit*u(.05, .92)
        elif kind in ("barrel", "slice"):
            r = w*.22
            x, y = r*u(-.55, .65), h*u(-.42, .42)
            q = 10**u(-.8, .8) if stress else u(.6, 1.5)
        else:
            r = min(w, d)*.35
            q = u(.32, .52) if stress else u(.02, .3)
            x, y = u(-.15, .15)*r, u(-.15, .15)*r
        return kind, [w, d, h, r, x, y, q]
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


def spline(kind, args):
    from math import tau
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge as Edge,
                                    BRepBuilderAPI_MakeFace as Face,
                                    BRepBuilderAPI_MakeWire as Wire)
    from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism, BRepPrimAPI_MakeRevol
    from OCP.collections import Array1_gp_Pnt, Array1_double
    from OCP.Geom import Geom_BezierCurve
    from OCP.gp import gp_Ax1, gp_Vec

    def array(cls, values):
        result = cls(1, len(values))
        for i, value in enumerate(values, 1):
            result.SetValue(i, value)
        return result

    _, _, h, r, x, y, q = args
    if kind in ("barrel", "slice"):
        a, b = o.gp_Pnt(r, 0, 0), o.gp_Pnt(r, 0, h)
        start, end = o.gp_Pnt(), o.gp_Pnt(0, 0, h)
        poles = array(Array1_gp_Pnt, [a, o.gp_Pnt(r+x, 0, h/2+y), b])
        profile = Geom_BezierCurve(poles, array(Array1_double, [1., q, 1.]))
        wire = Wire(Edge(start, a).Edge(), Edge(profile).Edge(),
                    Edge(b, end).Edge(), Edge(end, start).Edge()).Wire()
        axis = gp_Ax1(start, o.gp_Dir(0, 0, 1))
        return BRepPrimAPI_MakeRevol(Face(wire).Face(), axis).Shape()
    poles = []
    for i in range(15):
        angle = tau*(i % 12)/12
        radius = r*(1+q*cos(3*angle))
        poles.append((radius*cos(angle), radius*sin(angle)))
    # Express each uniform cubic span as a separate Bezier. Integrating
    # a single periodic edge in the referee can miss the knot breaks.
    wire = Wire()
    for i in range(12):
        def point(weights):
            return o.gp_Pnt(*(sum(w*p[j] for w, p in zip(weights, poles[i:i+4]))/6
                              for j in (0, 1)), 0.)
        controls = [point(w) for w in [(1, 4, 1, 0), (0, 4, 2, 0), (0, 2, 4, 0), (0, 1, 4, 1)]]
        wire.Add(Edge(Geom_BezierCurve(array(Array1_gp_Pnt, controls))).Edge())
    base = Face(wire.Wire()).Face()
    return BRepPrimAPI_MakePrism(base, gp_Vec(0, 0, h)).Shape()


def reference(kind, args):
    if kind in spherical.ALL:
        return spherical.reference(kind, args)
    if kind in oblique.KINDS:
        return oblique.reference(kind, args)
    if kind in clearance.KINDS:
        return clearance.reference(kind, args)
    if kind in production.KINDS:
        return production.reference(kind, args)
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
    if kind in ("counterbore", "countersink"):
        for offset in (-x, x):
            blank = apply(cut, blank, cylinder((offset, 0, -h), (0, 0, 1), q*r, 3*h))
            if kind == "counterbore":
                tool = cylinder((offset, 0, y), (0, 0, 1), r, h)
            else:
                # Only the frustum above the drill diameter removes material.
                axis = o.gp_Ax2(o.gp_Pnt(offset, 0, y), o.gp_Dir(0, 0, 1))
                tool = o.BRepPrimAPI_MakeCone(axis, q*r, r, h-y).Shape()
            blank = apply(cut, blank, tool)
        return blank
    if kind in ("overlap", "flange"):
        from math import tau
        if kind == "flange":
            blank = o.BRepPrimAPI_MakeCylinder(w/2, h).Shape()
            blank = apply(cut, blank, cylinder((0, 0, -h), (0, 0, 1), y, 3*h))
        n = 6 if kind == "flange" else 2
        for i in range(n):
            angle = tau*i/n + q
            blank = apply(cut, blank, cylinder((x*cos(angle), x*sin(angle), -h), (0, 0, 1), r, 3*h))
        return blank
    if kind == "reducer":
        outside = o.BRepPrimAPI_MakeCone(x, r, h).Shape()
        return apply(cut, outside, cylinder((0, 0, -h), (0, 0, 1), y, 3*h))
    if kind == "dish":
        return apply(cut, blank, o.BRepPrimAPI_MakeSphere(o.gp_Pnt(x, y, h), r).Shape())
    if kind == "slant":
        return apply(cut, blank, cylinder((x-q*h, y, -h), (q, 0, 1), r, 4*h))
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
    if kind == "tray":
        pocket = o.BRepPrimAPI_MakeBox(o.gp_Pnt(r-w/2, r-d/2, r), w-2*r, d-2*r, h).Shape()
        return apply(cut, blank, pocket)
    if kind == "cup":
        outer = o.BRepPrimAPI_MakeCylinder(w/2, h).Shape()
        return apply(cut, outer, cylinder((0, 0, r), (0, 0, 1), w/2-r, h))
    if kind in ("barrel", "slice", "lobed", "pierced"):
        part = spline(kind, args)
        if kind == "pierced":
            return apply(cut, part, bore(r*.25))
        if kind == "slice":
            lower = o.BRepPrimAPI_MakeBox(o.gp_Pnt(-2*r, -2*r, -h), 4*r, 4*r, 1.5*h).Shape()
            return apply(o.BRepAlgoAPI_Common, part, lower)
        return part
    if kind in ("rim", "hub"):
        blank = o.BRepPrimAPI_MakeCylinder(w/2, h).Shape()
    if kind == "socket":
        stock = blank
        p = o.gp_Pnt(x-.3*w, y-.3*d, h*q)
        blank = o.BRepPrimAPI_MakeBox(p, .6*w, .6*d, h).Shape()
    maker = (o.BRepFilletAPI_MakeChamfer if kind in ("bevel", "hub")
             else o.BRepFilletAPI_MakeFillet)(blank)
    edges = o.entities(blank, o.TopAbs_EDGE)
    selected = 0
    for i in range(1, edges.Extent()+1):
        edge = o.TopoDS.Edge(edges.FindKey(i))
        c = BRepAdaptor_Curve(edge)
        upright = c.GetType() == GeomAbs_Line and abs(c.Line().Direction().Z()) > 1-1e-10
        if (kind == "round" or (kind in ("plate", "bevel", "socket") and upright)
                or (kind in ("rim", "hub") and c.GetType() == GeomAbs_Circle)):
            maker.Add(r, edge)
            selected += 1
    if selected != {"round": 12, "plate": 4, "rim": 2, "bevel": 4, "hub": 2, "socket": 4}[kind]:
        raise ValueError("unexpected fillet selection")
    maker.Build()
    if not maker.IsDone():
        raise ValueError("edge treatment failed")
    result = maker.Shape()
    if kind == "socket":
        return apply(cut, stock, result)
    return apply(cut, result, bore(h*q)) if kind == "plate" else result


def clipped(params, union=False):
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
    volume, area = twice*.4*h, twice+perim*.8*h
    centre = [mx/(3*twice), my/(3*twice), .6*h]
    if union:
        # Additive volume and moments. The two boundaries partition
        # into those of the union and intersection for transverse cuts.
        first, second = w*d*h, 4*a*b*1.2*h
        total = first+second-volume
        centre = [(u*first+v*second-z*volume)/total
                  for u, v, z in zip((0, 0, .5*h), (x, y, .8*h), centre)]
        volume = total
        area = 2*(w*d+(w+d)*h)+8*a*b+4*(a+b)*1.2*h-area
    return [volume*1e-9, area*1e-6, *(v*1e-3 for v in centre)]


def agrees(a, b):
    return (len(a) == len(b) == 5
            and all(isclose(x, y, rel_tol=1e-7, abs_tol=1e-13) for x, y in zip(a[:2], b[:2]))
            and dist(a[2:], b[2:]) <= 1e-8)


def exchange(exe, kind, params, seed):
    """Reimport the second STEP generation and visit even coincident occurrences."""
    from OCP.TopExp import TopExp_Explorer
    try:
        p = subprocess.run([exe, kind, *map(str, params), "exchange", str(seed)],
                           capture_output=True, timeout=20)
        if p.returncode:
            raise ValueError(f"exit {p.returncode} {p.stderr[-500:].decode(errors='replace')}")
        header, marker, data = p.stdout.partition(b"ISO-10303-21;")
        expected = [list(map(float, line.split())) for line in header.splitlines()]
        if not marker or not expected:
            raise ValueError("missing assembly")
    except (ValueError, subprocess.TimeoutExpired) as exc:
        return {"openkernel": str(exc)}
    try:
        shape = o.read_step(marker+data)
        it = TopExp_Explorer(shape, o.TopAbs_SOLID)
        while it.More():
            valid, values = o.measure(it.Current())
            if not valid:
                raise ValueError("invalid imported solid")
            for i, target in enumerate(expected):
                if agrees(target, values[3:8]):
                    expected.pop(i)
                    break
            else:
                return {"mismatch": {"occt": values[3:8], "remaining": expected}}
            it.Next()
        if expected:
            return {"missing": expected}
    except Exception as exc:
        return {"occt": str(exc)}
    return {}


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
    if kind in oblique.KINDS or kind in spherical.ALL:
        family = spherical if kind in spherical.ALL else oblique
        analytic = family.properties(kind, params)
        for name, values in (("openkernel", actual), ("occt", expected)):
            if not agrees(values, analytic):
                errors[name] = {"measured": values, "analytic": analytic}
        if errors:
            return errors
    if kind == "jaws":
        analytic = production.jaw_properties(params)
        for name, values in (("openkernel", actual), ("occt", expected)):
            if not all(isclose(v, ref, rel_tol=2e-12) for v, ref in zip(values[:2], analytic)):
                errors[name] = {"measured": values[:2], "analytic": analytic}
        if errors:
            return errors
    if not agrees(actual, expected):
        mismatch = {"openkernel": actual, "occt": expected}
        if kind in ("common", "fuse"):
            mismatch["polygon"] = clipped(params, kind == "fuse")
        return {"mismatch": mismatch}
    return {}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--seed", type=int, action="append", help="repeat for multiple streams")
    parser.add_argument("--suite", choices=SUITES, default="classic")
    parser.add_argument("--start", type=int, default=0)
    parser.add_argument("--count", type=int, default=128)
    parser.add_argument("--stress", action="store_true", help="sample near feature limits")
    parser.add_argument("--exchange", action="store_true", help="round-trip parts and assemblies through XT and STEP")
    args = parser.parse_args()
    if args.start < 0 or args.count < 1 or not args.exe.is_file():
        parser.error("expected an executable, nonnegative start and positive count")
    bad = False
    for seed in args.seed or [777]:
        passed, failed = Counter(), Counter()
        for i in range(args.start, args.start+args.count):
            kind, params = generate(seed, i, args.stress, args.suite)
            if args.exchange:
                graph = Random(f"exchange/{seed}/{i}").getrandbits(64)
                errors = exchange(args.exe.resolve(), kind, params, graph)
            else:
                errors = compare(args.exe.resolve(), kind, params)
            if errors:
                bad = True
                failed[kind] += 1
                print(json.dumps(dict(seed=seed, suite=args.suite, stress=args.stress, exchange=args.exchange, index=i,
                                      kind=kind, params=params, errors=errors)), flush=True)
            else:
                passed[kind] += 1
        print(json.dumps(dict(seed=seed, suite=args.suite, stress=args.stress, exchange=args.exchange, start=args.start,
                              count=args.count, passed=passed, failed=failed)), flush=True)
    raise SystemExit(int(bad))


if __name__ == "__main__":
    main()
