"""The teddy bear's rounded volume and area, worked out without the kernel.

The bear: a cube of side 2 at the origin corner with a bar 2 long and 2
square along each axis, rounded with radius 1 at the middle vertex
(2, 2, 2), convex edges first. The convex rounds are cylinders about axes
through (1, 1, 1); run on past the vertex they leave between them the unit
cube [1, 2]^3 less three quarter cylinders (Steinmetz). The concave rounds
then run 1 along what is left of their edges, each ending flat on a
square's corner less a quarter disc, and the ball rolls on between pairs of
convex rounds to the middle, where it touches all three with its centre at
K = (1 + sqrt 2)(1, 1, 1).

The last region, FILLED, is bounded by the three flat ends, a part of each
convex round, the three strips the ball sweeps and a triangle of the ball
in the middle. Its volume is a third of the flux of the position vector out
through them. Everything is in closed form except the strips' flux, a
smooth double integral done here by quadrature.

    python3 demos/fillets/teddy_exact_volume.py
"""
import numpy as np
from scipy import integrate

SPANDREL = 1 - np.pi / 4          # a unit square's corner less a quarter disc
CUT = 1 - (3 * np.pi / 4 - np.sqrt(2))  # the unit cube less three quarter cylinders


def centre(phi):
    """The ball's centre, 2 from the x and z axes through (1, 1, 1)."""
    return np.array([1 + 2 * np.cos(phi), 1 + 2 * np.sin(phi), 1 + 2 * np.cos(phi)])


def toward(phi, t):
    """From the ball's centre to its surface, from one contact to the other."""
    a = -np.array([0, np.sin(phi), np.cos(phi)])
    b = -np.array([np.cos(phi), np.sin(phi), 0])
    angle = np.arccos(np.clip(a @ b, -1, 1))
    return (np.sin((1 - t) * angle) * a + np.sin(t * angle) * b) / np.sin(angle)


def strip(flux):
    """A strip's flux of the position vector, or its area."""

    def point(phi, t):
        return centre(phi) + toward(phi, t)

    def integrand(t, phi):
        h = 1e-6
        along = (point(phi + h, t) - point(phi - h, t)) / (2 * h)
        across = (point(phi, t + h) - point(phi, t - h)) / (2 * h)
        normal = np.cross(along, across)
        if not flux:
            return np.linalg.norm(normal)
        # Out of the filled region is toward the ball's centre.
        return -np.sign(normal @ toward(phi, t)) * (point(phi, t) @ normal)

    value, _ = integrate.dblquad(integrand, 0, np.pi / 4, 0, 1, epsabs=1e-11, epsrel=1e-11)
    return value


TRIANGLE = 3 * np.arccos(1 / 3) - np.pi  # of the unit ball, sides a sixth of a turn


def area():
    """The rounded bear's area; it is the same whichever family goes first.

    Convex first: the six flat faces at the vertex are left 1 by 1; each
    bar's end loses a square's corner less a quarter disc, and each of the
    three large faces gains one; each convex round is a quarter cylinder
    from the bar's end back to its two lines of contact with the ball,
    3 pi/2 - 2 sqrt 2; each concave round is a quarter cylinder 1 long.
    """
    flat = 6 * 1 + 3 * (4 - SPANDREL) + 3 * (12 + SPANDREL)
    rounds = 3 * (3 * np.pi / 2 - 2 * np.sqrt(2)) + 3 * (np.pi / 2)
    return flat + rounds + 3 * strip(False) + TRIANGLE


def filled():
    flat_ends = -3 * SPANDREL
    rounds = -3 * (np.sqrt(2) + 1 + np.pi / 4)
    # The triangle of the ball: its corners are where the ball touches.
    k = (1 + np.sqrt(2)) * np.ones(3)
    corners = [np.array(c) / np.sqrt(2) for c in ([0, -1, -1], [-1, 0, -1], [-1, -1, 0])]
    middle = -np.ones(3) / np.sqrt(3)
    normal_integral = np.zeros(3)
    for i in range(3):
        a, b = corners[i], corners[(i + 1) % 3]
        inward = np.cross(a, b) / np.linalg.norm(np.cross(a, b))
        inward *= np.sign(inward @ middle)
        normal_integral += 0.5 * np.arccos(a @ b) * inward
    triangle = -(k @ normal_integral) - TRIANGLE
    return (flat_ends + rounds + 3 * strip(True) + triangle) / 3


if __name__ == "__main__":
    fill = filled()
    convex_first = 32 - 3 * SPANDREL * 2 - CUT + 3 * SPANDREL * 1 + fill
    print(f"filled between the rounds: {fill:.12f}")
    print(f"cut past the vertex:       {CUT:.12f}")
    print(f"convex first (hollow):     {convex_first:.12f}")
    print(f"concave first (raised):    {64 - convex_first:.12f}")
    print(f"area, either way:          {area():.12f}")
