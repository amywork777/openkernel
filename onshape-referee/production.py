"""Synthetic machined, formed and molded parts. All dimensions in mm except q."""
from math import asin, pi, sin, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge as Edge, BRepBuilderAPI_MakeWire as Wire
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace as Face
from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
from OCP.GC import GC_MakeArcOfCircle
from OCP.gp import gp_Vec
import occt as o

BENDS = ("angle", "channel", "zclip")
KINDS = ("keyway", "seal", "tslot", "jaws", *BENDS, "vents", "cap", "posts", "ribs", "latch")


def dimensions(kind, w, d, h, q, rng, stress):
    u = rng.uniform
    gap = 10**u(-4, -2)
    if kind == "keyway":
        r = w*u(.17, .25)
        y = r*u(.22, .50)
        x = sqrt((w/2)**2-y*y)-gap if stress else r*1.3
    elif kind == "seal":
        r, x = .23*w, .31*w
        y = gap if stress else h*u(.35, .8)
    elif kind == "tslot":
        x = w*u(.34, .52)
        r, y = x*q, gap if stress else h*u(.12, .38)
    elif kind == "jaws":
        r = min(w, d)*u(.12, .28)
        depth = rng.choice([0., gap, -gap]) if stress else r*q
        x, y = w/2+r-depth, .05*min(w, d)
    elif kind in BENDS:
        h, t = u(18, 42), u(.8, 2.3)
        r = t*u(.8, 2.2)
        x, y = t, t*(1+q)+(gap if stress else u(2, 7))
    elif kind == "vents":
        h, r = u(.8, 2.5), d*u(.032, .07)
        x, y = w*.24, 2*r+(gap if stress else d*u(.025, .065))
    elif kind == "cap":
        r = .35*min(w, d)
        x, y = gap if stress else h*u(.01, .05), min(.2*r, h*u(.08, .17))
    elif kind == "posts":
        r, y = min(w, d)*u(.07, .13), h*u(.10, .24)
        x = r-u(.01, .04)*h
        if stress:
            q = 1-gap/x
    elif kind == "ribs":
        r = h*u(.07, .16)
        x, y = r*u(.5, .8), h-gap if stress else h*u(.4, .8)
    elif kind == "latch":
        d, h = u(10, 22), u(8, 18)
        r, x = h*u(.14, .21), h*u(.45, .86)
        y = .14*d+gap if stress else w*.22
    else:
        raise ValueError(kind)
    return [w, d, h, r, x, y, q]


def jaw_properties(args):
    """Volume and area in SI, including cuts too small for the bulk comparison."""
    w, d, h, r, x, y, _ = args
    depth = max(0., w/2+r-x)
    theta = 2*asin(sqrt(depth/(2*r)))
    # Twice the segment area leaves the end face. Each wall trades a
    # chord for an arc of angle 2 theta. The two drills go all the way through.
    segment = r*r*(theta-.5*sin(2*theta))
    end = w*d-2*pi*y*y-2*segment
    perimeter = 2*(w+d)+4*pi*y+4*r*(theta-sin(theta))
    return [end*h*1e-9, (2*end+perimeter*h)*1e-6]


def prism(path, d):
    """Extrude an XZ polygon with optional quarter rounds given by endpoint and centre."""
    def pt(x, z):
        return o.gp_Pnt(x, d/2, z)

    wire = Wire()
    a, b = path[0]
    for x, z, *centre in path[1:]+path[:1]:
        if centre:
            u, v = centre
            mid = pt(u+(a+x-2*u)/sqrt(2), v+(b+z-2*v)/sqrt(2))
            edge = Edge(GC_MakeArcOfCircle(pt(a, b), mid, pt(x, z)).Value())
        else:
            edge = Edge(pt(a, b), pt(x, z))
        wire.Add(edge.Edge())
        a, b = x, z
    return BRepPrimAPI_MakePrism(Face(wire.Wire()).Face(), gp_Vec(0, -d, 0)).Shape()


def reference(kind, args):
    w, d, h, r, x, y, q = args

    def box(a, b, z, width, depth, height):
        return o.BRepPrimAPI_MakeBox(o.gp_Pnt(a, b, z), width, depth, height).Shape()

    def axis(a, b, z):
        return o.gp_Ax2(o.gp_Pnt(a, b, z), o.gp_Dir(0, 0, 1))

    def drill(a, b, radius):
        return o.BRepPrimAPI_MakeCylinder(axis(a, b, -h), radius, 3*h).Shape()

    def apply(a, b, op=o.BRepAlgoAPI_Cut):
        maker = op(a, b)
        if not maker.IsDone():
            raise ValueError("Boolean failed")
        return maker.Shape()

    if kind in BENDS:
        t, clearance = x, y
        b = w/2
        outer = r+t
        a = b-outer
        path = [(-a, t), (-b+t, outer, -a, outer), (-b+t, h), (-b, h),
                (-b, outer), (-a, 0, -a, outer)]
        if kind == "angle":
            path += [(b, 0), (b, t)]
        elif kind == "channel":
            path += [(a, 0), (b, outer, a, outer), (b, h), (b-t, h),
                     (b-t, outer), (a, t, a, outer)]
        else:
            path += [(a, 0), (b-t, -r, a, -r), (b-t, -h), (b, -h),
                     (b, -r), (a, t, a, -r)]
        part = prism(path, d)
        for v in (-d/4, d/4):
            part = apply(part, drill(-a+clearance, v, t*(1+q)))
        return part
    if kind == "latch":
        part = prism([(0, 0), (w, 0), (w, h*q), (w-x, h), (w-x, r), (0, r)], d)
        return apply(part, drill(y, 0, .14*d))
    if kind == "cap":
        cup = o.BRepPrimAPI_MakeCone(r, r+x, h).Shape()
        core = o.BRepPrimAPI_MakeCone(axis(0, 0, y), r-y+x*y/h, r-y+x, h-y).Shape()
        return apply(cup, core)
    if kind in ("keyway", "seal"):
        part = o.BRepPrimAPI_MakeCylinder(w/2, h).Shape()
        if kind == "keyway":
            part = apply(part, drill(0, 0, r))
            return apply(part, box(0, -y, -h, x, 2*y, 3*h))
        groove = o.BRepPrimAPI_MakeCylinder(axis(0, 0, y), x, h).Shape()
        part = apply(part, apply(groove, drill(0, 0, r)))
        part = apply(part, drill(0, 0, r*q))
        for a in (-.41*w, .41*w):
            part = apply(part, drill(a, 0, w*.04))
        return part
    if kind == "posts":
        part = box(-w/2, -d/2, 0, w, d, y)
        for a in (-w/4, w/4):
            foot = r+(x-r)*y/(2*h-y)
            post = o.BRepPrimAPI_MakeCone(axis(a, 0, y), foot, x, h-y).Shape()
            part = apply(part, post, o.BRepAlgoAPI_Fuse)
            part = apply(part, drill(a, 0, q*x))
        return part
    part = box(-w/2, -d/2, 0, w, d, h)
    if kind == "ribs":
        # Mill three pockets leaving webs, then skim the web tops.
        for left, right in [(-w/2+r, -w/5-x/2), (-w/5+x/2, w/5-x/2), (w/5+x/2, w/2-r)]:
            part = apply(part, box(left, -d/2+r, r, right-left, d-2*r, h))
        return apply(part, box(-w/2+r, -d/2+r, y, w-2*r, d-2*r, h))
    if kind == "jaws":
        for a in (-x, x):
            part = apply(part, drill(a, 0, r))
        for b in (-d/4, d/4):
            part = apply(part, drill(0, b, y))
    elif kind == "tslot":
        part = apply(part, box(-r/2, -d, y+.2*h, r, 2*d, h))
        part = apply(part, box(-x/2, -d, y, x, 2*d, .4*h))
        for a in (-.38*w, .38*w):
            part = apply(part, drill(a, 0, w*.04))
    elif kind == "vents":
        for b in (-y, 0, y):
            part = apply(part, box(-x, b-r, -h, 2*x, 2*r, 3*h))
            for a in (-x, x):
                part = apply(part, drill(a, b, r))
    else:
        raise ValueError(kind)
    return part
