"""Independent checks from the generating sections. Argument lengths are mm."""

from math import cos, sin, hypot, pi, tau, fsum
import oblique
import spherical


def integrate(f, end, n):
    # Composite Simpson. Integrate each smooth polynomial span separately.
    if n < 2 or n % 2:
        raise ValueError("need an even panel count")
    values = [f(end * i / n) for i in range(n + 1)]
    return [
        end
        / (3 * n)
        * fsum(a * (1 if i in (0, n) else 4 if i % 2 else 2) for i, a in enumerate(col))
        for col in zip(*values)
    ]


def meridian(h, r, x, y, q, t):
    # Rational quadratic, with the middle pole displaced by (x,y).
    b = 2 * t * (1 - t)
    db = 2 - 4 * t
    den = 1 + (q - 1) * b
    dden = (q - 1) * db
    rho = r + x * q * b / den
    z = (h * t * t + (h / 2 + y) * q * b) / den
    return rho, z, x * q * db / den**2, (2 * h * t + (h / 2 + y) * q * db - z * dden) / den


def revolution(kind, h, r, x, y, q, n):
    def point(t):
        return meridian(h, r, x, y, q, t)

    end = 1.0
    if kind == "slice":
        lo = 0.0
        for _ in range(60):
            mid = (lo + end) / 2
            if point(mid)[1] < h / 2:
                lo = mid
            else:
                end = mid

    def section(t):
        rho, z, dr, dz = point(t)
        v = pi * rho * rho * dz
        return v, tau * rho * hypot(dr, dz), v * z

    v, wall, m = integrate(section, end, n)
    return v, wall + pi * (r * r + point(end)[0] ** 2), 0.0, 0.0, m / v


def lobes(kind, h, r, x, y, q, n):
    poles = []
    for i in range(12):
        a = tau * i / 12
        rho = r * (1 + q * cos(3 * a))
        poles.append((rho * cos(a), rho * sin(a)))

    def span(i):
        pts = (poles + poles)[i : i + 4]

        def integrand(t):
            b = [(1 - t) ** 3, 3 * t**3 - 6 * t * t + 4, -3 * t**3 + 3 * t * t + 3 * t + 1, t**3]
            db = [-3 * (1 - t) ** 2, 9 * t * t - 12 * t, -9 * t * t + 6 * t + 3, 3 * t * t]

            def apply(weights):
                return [fsum(p * w for p, w in zip(axis, weights)) / 6 for axis in zip(*pts)]

            u, v = apply(b)
            du, dv = apply(db)
            return (u * dv - v * du) / 2, hypot(du, dv)

        return integrate(integrand, 1, n)

    disk, rim = map(fsum, zip(*(span(i) for i in range(12))))
    # Threefold symmetry puts the uncut profile's centroid at the origin.
    bore = r / 4 if kind == "pierced" else 0
    removed = pi * bore * bore
    a = disk - removed
    return h * a, 2 * a + h * (rim + tau * bore), -x * removed / a, -y * removed / a, h / 2


def properties(kind, args, n=256):
    """Return V, A and centroid in SI, or None outside the controlled families."""
    if kind in oblique.KINDS:
        return oblique.properties(kind, args)
    if kind in spherical.ALL:
        return spherical.properties(kind, args)
    w, d, h, r, x, y, q = args
    if kind in ("barrel", "slice"):
        result = revolution(kind, h, r, x, y, q, n * 32)
    elif kind in ("lobed", "pierced"):
        result = lobes(kind, h, r, x, y, q, n)
    elif kind == "slant":
        hole = pi * r * r * hypot(1, q)
        a = w * d - hole
        result = (
            a * h,
            2 * a + 2 * h * (w + d) + tau * r * h * hypot(1, q),
            -hole * (x + q * h / 2) / a,
            -hole * y / a,
            h / 2,
        )
    elif kind == "miter":
        outer = w / 2
        disk = pi * outer**2
        hole = pi * r * r
        # Linear roof z=h-qX over the outer disk and the eccentric bore.
        t = h - q * x
        v = disk * h - hole * t
        a = (disk - hole) * (1 + hypot(1, q)) + tau * (outer * h + r * t)
        mx = -q * disk * outer**2 / 4 - hole * (x * t - q * r * r / 4)
        mz = (disk * (h * h + (q * outer) ** 2 / 4) - hole * (t * t + (q * r) ** 2 / 4)) / 2
        result = v, a, mx / v, -hole * y * t / v, mz / v
    else:
        return None
    v, a, *c = result
    return [v * 1e-9, a * 1e-6, *(t * 1e-3 for t in c)]
