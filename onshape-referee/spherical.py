"""Independent spherical sections and ball-ended tooling in millimeters."""
from math import asin, cos, pi, sin, sqrt, tau

SECTIONS = ("crown", "race", "shade", "optic", "scallop")
KINDS = (*SECTIONS, "dimple", "coin", "stud")
OPPOSED = ("flats", "ballseat", "balljoint")
ALL = KINDS + OPPOSED


def dimensions(kind, w, d, h, q, rng, stress):
    u = rng.uniform
    angle = u(0., tau)
    radius = w/2
    if kind in OPPOSED:
        # The opposite plane crosses the south pole at h = R*(1-q).
        q = u(.76, .87)
        offset = 10**u(-4, -2) if stress else radius*u(.025, .075)
        h = radius*(1-q)+rng.choice([-1, 1])*offset
        t = radius*sqrt(1-q*q)
        r = radius*u(.90, 1.08)
        x, y = t*cos(angle), t*sin(angle)
    elif kind in SECTIONS:
        # The plane through the original north pole is n.p = R*q.
        q = u(.32, .66)
        offset = 10**u(-4, -2) if stress else radius*u(.04, .12)
        h = radius*(1-q)+rng.choice([-1, 1])*offset
        t = radius*sqrt(1-q*q)
        r = radius*u(1.08, 1.45) if kind in ("optic", "scallop") else radius*u(.82, .92)
        x, y = t*cos(angle), t*sin(angle)
    elif kind in ("dimple", "stud", "coin"):
        gap = 10**u(-4, -2) if stress else min(w, d)*u(.025, .055)
        r = (w if kind == "coin" else min(w, d))*u(.105, .15)
        q = u(.42, .85)
        rim = r*sqrt(q*(2-q))
        if kind == "coin":
            pitch = radius-rim-gap
            x, y = pitch*cos(angle), pitch*sin(angle)
            h = r*1.1
        elif kind == "stud":
            h, x, y = r, w/2-rim-gap, d*u(-.18, .18)
        else:
            h, x, y = q*r+gap, w*u(-.2, .2), d*u(-.2, .2)
    else:
        raise ValueError(kind)
    return [w, d, h, r, x, y, q]


def reference(kind, args):
    import occt as o
    w, d, h, r, x, y, q = args
    radius = w/2
    origin = o.gp_Pnt(0, 0, 0)

    def apply(body, tool, op=o.BRepAlgoAPI_Cut):
        result = op(body, tool)
        if not result.IsDone():
            raise ValueError("Boolean failed")
        return result.Shape()

    if kind in OPPOSED:
        # Start from a different pole. Oversize circular cutters put the
        # same two planes on the ball as the rectangular stock cutters.
        stock = o.gp_Ax2(origin, o.gp_Dir(-x, -y, radius*(1+q)))
        part = o.BRepPrimAPI_MakeSphere(stock, radius).Shape()

        def flat(n, d):
            p = o.gp_Pnt(*(v*d for v in n.Coord()))
            return o.BRepPrimAPI_MakeCylinder(o.gp_Ax2(p, n), w, w).Shape()

        part = apply(part, flat(o.gp_Dir(0, 0, 1), .8*radius))
        axis = o.gp_Dir(x, y, -radius*q)
        b = radius-h
        if kind == "flats":
            return apply(part, flat(axis, b))
        distance = b+sqrt(r*r-radius**2+b*b)
        p = o.gp_Pnt(*(v*distance for v in axis.Coord()))
        tool = o.BRepPrimAPI_MakeSphere(o.gp_Ax2(p, axis), r).Shape()
        return apply(part, tool, o.BRepAlgoAPI_Cut if kind == "ballseat" else o.BRepAlgoAPI_Fuse)
    if kind in SECTIONS:
        axis = o.gp_Dir(x, y, radius*q)
        frame = o.gp_Ax2(origin, axis)
        a = radius-h
        if kind in ("optic", "scallop"):
            distance = a+sqrt(r*r-radius**2+a*a)
            p = o.gp_Pnt(*(v*distance for v in axis.Coord()))
            blank = o.BRepPrimAPI_MakeSphere(frame, radius).Shape()
            other = o.BRepPrimAPI_MakeSphere(o.gp_Ax2(p, axis), r).Shape()
            return apply(blank, other, o.BRepAlgoAPI_Common if kind == "optic" else o.BRepAlgoAPI_Cut)
        lo, hi = (a, radius) if kind == "crown" else (-.28*radius, a)
        part = o.BRepPrimAPI_MakeSphere(frame, radius, asin(lo/radius), asin(hi/radius)).Shape()
        if kind == "shade":
            part = apply(part, o.BRepPrimAPI_MakeSphere(frame, r).Shape())
        return part

    def ball(u, v):
        return o.BRepPrimAPI_MakeSphere(o.gp_Pnt(u, v, h+r*(1-q)), r).Shape()

    if kind == "coin":
        part = o.BRepPrimAPI_MakeCylinder(radius, h).Shape()
        for u, v in [(x, y), (y, -x), (-x, -y), (-y, x)]:
            part = apply(part, ball(u, v))
        return part
    stock = o.BRepPrimAPI_MakeBox(o.gp_Pnt(-w/2, -d/2, 0), w, d, h).Shape()
    return apply(stock, ball(x, y), o.BRepAlgoAPI_Fuse if kind == "stud" else o.BRepAlgoAPI_Cut)


def properties(kind, args):
    w, d, h, r, x, y, q = args
    radius = w/2

    # Integrate horizontal disks. Return volume, lateral area and
    # first moment along the axis about the sphere center.
    def zone(s, lo, hi):
        v = pi*(s*s*(hi-lo)-(hi**3-lo**3)/3)
        m = pi*(hi**2-lo**2)*(s*s/2-(hi**2+lo**2)/4)
        return v, tau*s*(hi-lo), m

    if kind in OPPOSED:
        a, b = .8*radius, radius-h
        # Both removed caps are disjoint. Their volumes and areas can
        # be integrated along one axis, their moments must be rotated.
        volume, area, _ = zone(radius, -b, a)
        area += pi*(radius**2-a*a)
        _, _, top = zone(radius, a, radius)
        _, _, bottom = zone(radius, b, radius)
        m = -bottom
        if kind == "flats":
            area += pi*(radius**2-b*b)
        else:
            c = sqrt(r*r-radius**2+b*b)
            if kind == "ballseat":
                v, s, z = zone(r, -r, -c)
                v, z = -v, -z
            else:
                v, s, z = zone(r, -c, r)
            volume += v
            area += s
            m += z+(b+c)*v
        moments = [m*x/radius, m*y/radius, -top-m*q]
    elif kind in SECTIONS:
        a = radius-h
        if kind in ("race", "shade"):
            lo = -.28*radius
            volume, area, m = zone(radius, lo, a)
            area += pi*(2*radius**2-lo*lo-a*a)
            if kind == "shade":
                v, s, z = zone(r, lo, a)
                volume -= v
                area += s-pi*(2*r*r-lo*lo-a*a)
                m -= z
        elif kind == "crown":
            volume, area, m = zone(radius, a, radius)
            area += pi*(radius**2-a*a)
        else:
            b = sqrt(r*r-radius**2+a*a)
            v, s, z = zone(r, -r, -b)
            if kind == "optic":
                volume, area, m = zone(radius, a, radius)
                volume += v
                m += z+(a+b)*v
            else:
                volume, area, m = zone(radius, -radius, a)
                volume -= v
                m -= z+(a+b)*v
            area += s
        moments = [m*i for i in (x/radius, y/radius, q)]
    else:
        base, perimeter, n = (pi*radius**2, tau*radius, 4) if kind == "coin" else (w*d, 2*(w+d), 1)
        z = r*(1-q)
        if kind == "stud":
            v, s, m = zone(r, -z, r)
        else:
            v, s, m = zone(r, -r, -z)
            v, m = -v, -m
        volume = base*h+n*v
        area = 2*base+perimeter*h+n*(s-pi*(r*r-z*z))
        mx, my = (0., 0.) if n == 4 else (x*v, y*v)
        moments = [mx, my, base*h*h/2+n*((h+z)*v+m)]
    return [volume*1e-9, area*1e-6, *(m/volume*1e-3 for m in moments)]
