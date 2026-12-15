"""Angled stock, paired elliptic rims and angled drills, in mm."""
from math import cos, hypot, sin, tau

KINDS = ("shim", "seat", "riser", "stand", "splay", "perfs", "hood", "funnel")


def dimensions(kind, w, d, h, q, rng, stress):
    u = rng.uniform
    span = min(w, d)
    gap = 10**u(-4, -2) if stress else span*u(.025, .075)
    r = span*u(.065, .11)
    if kind in ("shim", "seat"):
        angle = u(0., tau)
        q = u(.25, .57)
        rise = w*u(.10, .19)
        x, y = rise*cos(angle), rise*sin(angle)
        h, r = rise+gap, w*u(.15, .32)
    elif kind == "riser":
        h = .52*w
        x, y = .5*w-r-gap, d*u(-.2, .2)
    elif kind == "stand":
        x, y = .30*span, .06*span
        h = y+q*x+gap
    elif kind == "splay":
        q = u(.12, .38)
        h = min(h, .30*w)
        x, y = r*hypot(1, q)+gap/2, d*u(-.15, .15)
    elif kind == "perfs":
        h = u(1., 3.)
        r = span*u(.045, .085)
        x, y = -.5*q*h, 2*r+gap
    elif kind in ("hood", "funnel"):
        x, y = .35*w, 0.
        h, r = q*x+gap, w*u(.14, .25)
    else:
        raise ValueError(kind)
    return [w, d, h, r, x, y, q]


def reference(kind, args):
    import occt as o
    w, d, h, r, x, y, q = args

    def apply(a, b, op=o.BRepAlgoAPI_Cut):
        maker = op(a, b)
        if not maker.IsDone():
            raise ValueError("Boolean failed")
        return maker.Shape()

    def trim(part, z, dx, dy=0., side=1):
        # The plane through (0,0,z) has gradient (dx,dy).
        n = o.gp_Dir(-side*dx, -side*dy, side)
        frame = o.gp_Ax2(o.gp_Pnt(0, 0, z), n)
        half = 2*max(w, d)
        a, b = frame.XDirection(), frame.YDirection()
        frame.SetLocation(o.gp_Pnt(*[z*(i == 3)-half*(a.Coord(i)+b.Coord(i)) for i in (1, 2, 3)]))
        return apply(part, o.BRepPrimAPI_MakeBox(frame, 2*half, 2*half, 2*half).Shape())

    def drill(part, u=0., v=0., slope=0.):
        axis = o.gp_Ax2(o.gp_Pnt(u-w*slope, v, -w), o.gp_Dir(slope, 0, 1))
        return apply(part, o.BRepPrimAPI_MakeCylinder(axis, r, 4*w).Shape())

    def plate(height):
        return o.BRepPrimAPI_MakeBox(o.gp_Pnt(-w/2, -d/2, 0), w, d, height).Shape()

    if kind in ("shim", "seat"):
        disk = o.BRepPrimAPI_MakeCylinder(w/2, 2*w).Shape()
        z = .65*w
        factor = q/hypot(x, y)
        top = trim(disk, z+h, x*(factor+2/w), y*(factor+2/w))
        ring = trim(top, z, x*factor, y*factor, -1)
        return drill(ring) if kind == "seat" else ring
    if kind == "riser":
        return trim(drill(plate(2*h), x, y), h, q)
    if kind == "stand":
        boss = trim(o.BRepPrimAPI_MakeCylinder(x, 2*w).Shape(), h, q)
        return drill(apply(plate(y), boss, o.BRepAlgoAPI_Fuse))
    if kind == "splay":
        return drill(drill(plate(h), x, y, q), -x, y, -q)
    if kind == "perfs":
        part = plate(h)
        for i in range(4):
            part = drill(part, x, (i-1.5)*y, q)
        return part
    if kind in ("hood", "funnel"):
        part = o.BRepPrimAPI_MakeCone(x, x+.04*w, w).Shape()
        return trim(drill(part) if kind == "funnel" else part, h, q)
    raise ValueError(kind)


def properties(kind, args):
    """Volume, area and first moments from planar sections, independently of both kernels."""
    from math import pi
    w, d, h, r, x, y, q = args
    tilt = hypot(1, q)
    base = w*d
    hole = pi*r*r
    mx = my = 0.
    if kind in ("shim", "seat"):
        # Integrate between two linear heights over an annulus. The
        # second moment per unit area is (outer² + inner²)/4.
        outer, inner = w/2, r if kind == "seat" else 0.
        disk = pi*(outer**2-inner**2)
        moment = disk*(outer**2+inner**2)/4
        rise = hypot(x, y)
        top = q+rise/outer
        bottom = .65*w
        volume = disk*h
        area = disk*(tilt+hypot(1, top)) + tau*(outer+inner)*h
        mx, my = moment*x/outer, moment*y/outer
        mz = volume*(bottom+h/2) + moment*(top**2-q**2)/2
    elif kind in ("splay", "perfs"):
        # Each horizontal section of an angled drill is an ellipse
        # translated linearly with height.
        n = 2 if kind == "splay" else 4
        removed = n*hole*tilt
        volume = (base-removed)*h
        area = 2*(base-removed)+2*(w+d)*h+n*tau*r*h*tilt
        if kind == "splay":
            my = -removed*h*y
        else:
            mx = -removed*h*(x+q*h/2)
        mz = volume*h/2
    elif kind == "riser":
        at_hole = h+q*x
        volume = base*h-hole*at_hole
        area = (base-hole)*(1+tilt)+2*(w+d)*h+tau*r*at_hole
        mx = q*base*w*w/12-hole*(x*at_hole+q*r*r/4)
        my = -hole*y*at_hole
        mz = (base*(h*h+q*q*w*w/12)-hole*(at_hole**2+q*q*r*r/4))/2
    elif kind == "stand":
        boss = pi*x*x
        volume = (base-boss)*y+(boss-hole)*h
        area = (base-hole)+(base-boss)+(boss-hole)*tilt
        area += 2*(w+d)*y+tau*(x*(h-y)+r*h)
        moment = (boss-hole)*(x*x+r*r)/4
        mx = q*moment
        mz = ((base-boss)*y*y+(boss-hole)*h*h+q*q*moment)/2
    elif kind in ("hood", "funnel"):
        # Subtract two cones sharing an apex. Project the top ellipse
        # onto XY, and use the constant projection factor on the wall.
        slope = .04
        apex = -x/slope
        k = 1-(q*slope)**2
        radius = x+slope*h
        shift = radius*q*slope/k
        top, bottom = pi*radius**2/k**1.5, pi*x*x
        upper, lower = top*(h-apex)/3, bottom*(-apex)/3
        wall = (top-bottom)*hypot(1, slope)/slope
        if kind == "hood":
            r = hole = 0.
        volume = upper-lower-hole*h
        area = bottom-hole+(top-hole)*tilt+wall+tau*r*h
        mx = .75*upper*shift-hole*q*r*r/4
        mz = (upper*(apex+3*(h+q*shift))-lower*apex)/4
        mz -= hole*(h*h+q*q*r*r/4)/2
    else:
        raise ValueError(kind)
    return [volume*1e-9, area*1e-6, *(m/volume*1e-3 for m in (mx, my, mz))]
