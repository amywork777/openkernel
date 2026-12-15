"""Offline reference parts with two curved trims separated by a known gap."""
from math import cos, hypot, sin, tau
import occt as o

KINDS = ("eccentric", "miter", "register", "gasket", "link", "nozzle", "standpipe", "button")


def dimensions(kind, w, d, h, q, rng, stress):
    u = rng.uniform
    angle = u(0., tau)
    radius = w/2
    if kind == "miter":
        h = w*u(.52, .65)
    elif kind == "register":
        radius = .32*min(w, d)
    elif kind == "standpipe":
        radius = .22*min(w, d)
    elif kind == "button":
        radius = .4*w
    elif kind in ("link", "gasket"):
        h = u(1., 3.)
        if kind == "link":
            angle = u(-1.2, 1.2)
            radius = d/2
    if kind == "gasket":
        # Four clearance holes outside the central port.
        r = u(.05, .10)*w
    else:
        r = radius*u(.22, .55)
    gap = 10**u(-4, -2) if stress else radius*u(.04, .16)
    offset = radius-r-gap
    return [w, d, h, r, offset*cos(angle), offset*sin(angle), q]


def reference(kind, args):
    w, d, h, r, x, y, q = args

    def axis(a, b, z):
        return o.gp_Ax2(o.gp_Pnt(a, b, z), o.gp_Dir(0, 0, 1))

    def rod(a, b, z, radius, height):
        return o.BRepPrimAPI_MakeCylinder(axis(a, b, z), radius, height).Shape()

    def plate(height):
        return o.BRepPrimAPI_MakeBox(o.gp_Pnt(-w/2, -d/2, 0), w, d, height).Shape()

    def apply(a, b, op=o.BRepAlgoAPI_Cut):
        operation = op(a, b)
        if not operation.IsDone():
            raise ValueError("Boolean failed")
        return operation.Shape()

    def drill(part, a=x, b=y, radius=r):
        return apply(part, rod(a, b, -h, radius, 4*h))

    if kind == "eccentric":
        return drill(rod(0, 0, 0, w/2, h))
    if kind == "miter":
        # Cut the inclined end before boring the tube.
        delta = 2*w/hypot(1, q)
        origin = o.gp_Pnt(-delta, -2*w, h+q*delta)
        end = o.gp_Ax2(origin, o.gp_Dir(q, 0, 1), o.gp_Dir(1, 0, -q))
        tool = o.BRepPrimAPI_MakeBox(end, 4*w, 4*w, 3*w).Shape()
        return drill(apply(rod(0, 0, 0, w/2, 2*h), tool))
    if kind == "register":
        return apply(drill(plate(h)), rod(0, 0, q*h, .32*min(w, d), h))
    if kind == "gasket":
        part = drill(rod(0, 0, 0, w/2, h), 0, 0, .2*w)
        for _ in range(4):
            part = drill(part, x, y)
            x, y = -y, x
        return part
    if kind == "link":
        part = plate(h)
        for sign in (-1, 1):
            end = rod(sign*w/2, 0, 0, d/2, h)
            part = apply(part, end, o.BRepAlgoAPI_Fuse)
            part = drill(part, sign*(w/2+x), sign*y)
        return part
    if kind == "nozzle":
        return drill(o.BRepPrimAPI_MakeCone(w/2, w/2+.05*h, h).Shape())
    if kind == "standpipe":
        top = .22*min(w, d)
        foot = top+.04*h*(.84/.92)
        boss = o.BRepPrimAPI_MakeCone(axis(0, 0, .16*h), foot, top, .84*h).Shape()
        return drill(apply(plate(.16*h), boss, o.BRepAlgoAPI_Fuse))
    if kind == "button":
        core = o.BRepPrimAPI_MakeCone(axis(0, 0, .2*h), .4*w, .4*w+.024*h, .8*h).Shape()
        pin = rod(x, y, .2*h, r, .65*h)
        # A recess in the core leaves a pin on the cavity floor.
        return apply(rod(0, 0, 0, w/2, h), apply(core, pin))
    raise ValueError(kind)
