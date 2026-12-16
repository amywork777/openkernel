"""Finite open sheets with explicit support limits; lengths use model units."""
from pathlib import Path
from . import _native, Plane, Shape, _point, export_step, export_xt


class Sheet:
    """A sheet body, separate from solid Boolean/build-part operations."""

    def __init__(self, native):
        if not isinstance(native, _native.Sheet):
            raise TypeError("expected a native sheet")
        self._solid = native

    @classmethod
    def plane(cls, u=(0., 1.), v=(0., 1.), plane=Plane.XY):
        """Create a rectangular plane sheet with bounds in plane coordinates."""
        return cls(_native.Sheet.plane(plane.origin, plane.normal, plane.x_dir, u, v))

    @classmethod
    def ruled(cls, first, second, degree=1):
        """Interpolate two compatible rails and join them with an exact ruled patch.

        Interpolated rails must have identical knots (translated rails do).
        The rail direction determines which endpoints are paired.
        """
        return cls(_native.Sheet.ruled([_point(p) for p in first], [_point(p) for p in second], degree))

    @classmethod
    def from_faces(cls, shape, indices):
        """Copy zero-based native face indices from a solid, preserving trims."""
        return cls(_native.Sheet.from_faces(shape._solid, list(indices)))

    @classmethod
    def read(cls, path, unit="mm"):
        """Read STEP into mm/cm/m coordinates (default mm); XT is unitless."""
        path = Path(path)
        formats = {".step": "step", ".stp": "step", ".xt": "xt", ".x_t": "xt"}
        if path.suffix.lower() not in formats:
            raise ValueError("expected STEP or XT filename")
        return cls(_native.Sheet.from_text(path.read_text(), formats[path.suffix.lower()], unit))

    def trim(self, u, v):
        """Replace the boundary with a UV rectangle on the existing support."""
        return Sheet(self._solid.trim(u, v))

    def extend(self, u, v):
        """Bound a plane or polynomially extend a spline's entire support."""
        return Sheet(self._solid.extend(u, v))

    def untrim(self):
        """Recover the complete finite spline support domain."""
        return Sheet(self._solid.untrim())

    def offset(self, distance):
        """Exact normal offset; currently supports one planar face."""
        return Sheet(self._solid.offset(distance))

    def thicken(self, distance):
        """Make a solid from a planar polygon with signed thickness."""
        return Shape(self._solid.thicken(distance))

    @property
    def is_valid(self):
        return self._solid.valid()

    @property
    def counts(self):
        """Face, edge and vertex counts."""
        return self._solid.counts()

    def export_step(self, path, unit="mm"):
        return export_step(self, path, unit)

    def export_xt(self, path):
        return export_xt(self, path)


def sew_sheets(sheets):
    """Sew oriented planar polygons; returns Sheet if open, Shape if closed."""
    native = _native.sew([s._solid for s in sheets])
    return Sheet(native) if isinstance(native, _native.Sheet) else Shape(native)
