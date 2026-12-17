"""Surface sheets with explicit support limits; lengths use model units."""
from pathlib import Path
from . import _native, Plane, Shape, _point, export_step, export_xt


class Sheet:
    """A sheet body, separate from solid Boolean/build-part operations."""

    def __init__(self, native):
        if not isinstance(native, _native.Sheet):
            raise TypeError("expected a native sheet")
        self._solid = native

    def with_tolerance(self, tolerance):
        """Assign an explicit sewing budget to edges and vertices; retain fin curves."""
        return Sheet(self._solid.with_tolerance(tolerance))

    def variable_offset(self, values, u=(0,1), v=(0,1)):
        """Normal displacement from scalar Bezier controls in the support UV chart."""
        return Sheet(self._solid.variable_offset(values, u, v))

    def extend_g2(self, u, v):
        """Extend with quadratic homogeneous end jets, preserving boundary C2."""
        return Sheet(self._solid.extend_g2(u, v))

    @classmethod
    def draft(cls, profile, height, angle, pull=(0,0,1)):
        """Draft a planar Bezier rail; angle is degrees, height is along pull.

        The rail lies perpendicular to pull. Positive angle tapers towards
        the rail's left when viewed along pull.
        """
        return cls(_native.Sheet.draft([_point(p) for p in profile], _point(pull), height, angle))

    @classmethod
    def bezier_surface(cls, points, weights=None):
        """Tensor Bezier control net (u rows, v columns), optionally rational."""
        return cls(_native.Sheet.bezier_surface([[_point(p) for p in row] for row in points], weights))

    @classmethod
    def loft(cls, sections, *, parameters=None, degree=3, guides=(), guide_parameters=(), weights=None):
        """Loft open Bezier sections; optional longitudinal guides intersect every station.

        guide_parameters locate rails across each section in [0,1]. Guide
        parameters along the loft match section stations (normalized to [0,1]).
        Interior and single guides are allowed. Guided curves are polynomial;
        unguided sections may supply rational weights. Directions are preserved.
        """
        curves = lambda values: [[_point(p) for p in curve] for curve in values]
        return cls(_native.Sheet.loft(curves(sections), weights, parameters, degree,
                                      curves(guides), list(guide_parameters)))

    @classmethod
    def sweep(cls, profile, path, *, twist=(0,), scale=(1,), x_axis=(1,0,0), tolerance=1e-6, weights=None):
        """Sweep an open local-XY Bezier profile along an open Bezier path.

        twist (degrees) and scale are Bernstein control values over normalized
        path parameter. Scale controls must be positive. x_axis fixes the
        initial profile X direction; a rotation-minimizing frame follows the path.
        """
        import math
        return cls(_native.Sheet.sweep([_point(p) for p in profile], weights,
            [_point(p) for p in path], [math.radians(t) for t in twist], list(scale),
            _point(x_axis), tolerance))

    def reversed(self):
        """Copy the sheet with its front and back reversed."""
        return Sheet(self._solid.reversed())

    @property
    def area(self):
        return self._solid.area()

    @property
    def parameter_domain(self):
        """Native support bounds, including infinity for unbounded analytic directions."""
        return self._solid.parameter_domain()

    def surface_point(self, u, v):
        """Evaluate the single supporting surface at native UV coordinates."""
        return self._solid.surface_point(u, v)

    def edges(self, samples=5):
        """Edge indices, boundary status and sampled positions for selecting rails."""
        return [{'index':i, 'boundary':b, 'points':p}
                for i,b,p in self._solid.edge_samples(samples)]

    @classmethod
    def revolve(cls, profile, origin=(0,0,0), axis=(0,0,1)):
        """Revolve an open Bezier profile into an exact rational sheet with end rings."""
        return cls(_native.Sheet.revolve([_point(p) for p in profile], _point(origin), _point(axis)))

    @classmethod
    def rational_fill(cls, polygon, numerators, weights, degree=3):
        """Homogeneous fill. Each numerator/weight jet is (position, derivative,
        second_derivative_or_None). Numerators are w*P, not Euclidean P;
        derivative fields differentiate w*P and w. Positive weight net required.
        """
        return cls(_native.Sheet.rational_fill(polygon, numerators, weights, degree))

    def tessellate(self, tolerance=0.1, angular_tolerance=15):
        return self._solid.mesh(tolerance, angular_tolerance)

    def to_trimesh(self, tolerance=0.1):
        return Shape(self._solid).to_trimesh(tolerance)

    def _repr_html_(self):
        return Shape(self._solid)._repr_html_()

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
    def fill(cls, polygon, positions, tangents, curvatures=None, degree=3):
        """Constrained N-sided polynomial fill in a convex CCW unit-square UV polygon.

        Each edge has a Bezier position field and inward derivative field.
        For UV edge (du,dv), tangents mean derivative along (-dv,du), without
        normalization. Curvatures, when supplied, are second derivatives in
        that direction. Incompatible boundary jets raise ValueError.
        """
        fields = lambda curves: [[_point(p) for p in c] for c in curves]
        return cls(_native.Sheet.fill(polygon, fields(positions), fields(tangents),
                                     None if curvatures is None else fields(curvatures), degree))

    @classmethod
    def fill_adjacent(cls, boundaries, *, polygon=None, degree=3):
        """Fill an ordered cycle of (sheet, edge index) with adjacent-face G1 tangency.

        Four sides default to a unit-square UV layout; other counts need a
        convex CCW polygon in [0,1]². Directions align automatically. Boundary
        position and tangent-plane residuals are checked; incompatible data raises.
        """
        boundaries = list(boundaries)
        if polygon is None:
            if len(boundaries) != 4:
                raise ValueError("supply a UV polygon for non-four-sided fills")
            polygon = [(0,0),(1,0),(1,1),(0,1)]
        return cls(_native.Sheet.fill_adjacent([s._solid for s,e in boundaries],
                    [e for s,e in boundaries], polygon, degree))

    @classmethod
    def boundary(cls, bottom, right, top, left):
        """Coons patch from four Bezier control polygons; opposite sides run alike."""
        return cls(_native.Sheet.boundary(*[[_point(p) for p in curve] for curve in (bottom, right, top, left)]))

    @classmethod
    def network(cls, u_curves, v_parameters, v_curves, u_parameters):
        """Gordon patch from crossing Bezier curves with parameters spanning [0,1]."""
        return cls(_native.Sheet.network([[ _point(p) for p in c] for c in u_curves], v_parameters,
                                        [[ _point(p) for p in c] for c in v_curves], u_parameters))

    @classmethod
    def blend(cls, first, second, first_tangents, second_tangents,
              first_curvatures=None, second_curvatures=None):
        """Hermite blend from Bezier position/vector control fields (C1 or C2).

        Tangents point in the blend's increasing transverse direction at both
        edges. With compatible neighbor jets these give G1/G2 boundaries.
        """
        controls = lambda values: None if values is None else [_point(p) for p in values]
        return cls(_native.Sheet.blend(*[controls(x) for x in
                   (first, second, first_tangents, second_tangents, first_curvatures, second_curvatures)]))

    def trim_wires(self, wires):
        """Replace trims with UV Bezier wires: loops of segments of control points.

        Outer loops run counterclockwise; holes clockwise. Wires must be
        simple, disjoint and closed, and stay inside the support domain.
        """
        return Sheet(self._solid.trim_wires(wires))

    def trim_polygon(self, outer, holes=()):
        """Convenience trim for UV polygons; holes need clockwise orientation."""
        loops = [list(outer)] + [list(h) for h in holes]
        return self.trim_wires([[[p, loop[(i+1) % len(loop)]] for i, p in enumerate(loop)] for loop in loops])

    @classmethod
    def from_faces(cls, shape, indices):
        """Copy native face indices, preserving trims. All faces form a closed skin."""
        if isinstance(shape, Sheet):
            return cls(shape._solid.subset(list(indices)))
        return cls(_native.Sheet.from_faces(shape._solid, list(indices)))

    @classmethod
    def read(cls, path, unit="mm"):
        """Read STEP into mm/cm/m coordinates (default mm); XT is unitless."""
        path = Path(path)
        formats = {".step": "step", ".stp": "step", ".xt": "xt", ".x_t": "xt"}
        if path.suffix.lower() not in formats:
            raise ValueError("expected STEP or XT filename")
        return cls(_native.Sheet.from_text(path.read_text(), formats[path.suffix.lower()], unit))

    @classmethod
    def read_faces(cls, path, indices, unit="mm"):
        """Extract selected faces from one imported STEP/XT solid or sheet."""
        path = Path(path)
        formats = {".step":"step", ".stp":"step", ".xt":"xt", ".x_t":"xt"}
        if path.suffix.lower() not in formats:
            raise ValueError("expected STEP or XT filename")
        return cls(_native.Sheet.from_text(path.read_text(), formats[path.suffix.lower()], unit, list(indices)))

    def trim(self, u, v):
        """Replace the boundary with a UV rectangle on the existing support."""
        return Sheet(self._solid.trim(u, v))

    def extend(self, u, v):
        """Extend to a UV window, continuing only the necessary spline support."""
        return Sheet(self._solid.extend(u, v))

    def untrim(self):
        """Recover the complete finite spline support domain."""
        return Sheet(self._solid.untrim())

    def offset(self, distance):
        """Normal offset of one plane, cylinder, sphere, torus or NURBS face."""
        return Sheet(self._solid.offset(distance))

    def thicken(self, distance, *, check_chord=None):
        """Thicken the sheet; optionally reject input/output mesh intersections.

        check_chord sets the global faceted screen's resolution. Passing it
        does not certify absence of continuous sub-chord contacts.
        """
        if check_chord is not None:
            return Shape(self._solid.thicken_checked(distance, check_chord))
        return Shape(self._solid.thicken(distance))

    def fillet(self, edge, radius):
        """Round a shared closed ring, trimming neighbors and adding a blend band."""
        return Sheet(self._solid.fillet(edge, radius))

    @staticmethod
    def certify_together(sheets):
        """Prove continuous separation within and between sheets; contacts unresolved."""
        return "certified" if _native.Sheet.certify_together([s._solid for s in sheets]) else "unresolved"

    def canonicalize_charts(self):
        """Return a copy with redundant vertices reconciled to exact UV endpoints."""
        return Sheet(self._solid.canonicalize_charts())

    def certify_offset(self, distance):
        """Continuous local focal exclusion on the full supporting charts.

        Returns 'certified' or 'unresolved'. This does not certify global
        injectivity, fitted offset accuracy, face joins or trim topology.
        """
        return "certified" if self._solid.certify_offset(distance) else "unresolved"

    def imprint(self, tool):
        """Split along a trimmed sheet tool, keeping all original surface regions."""
        return Sheet(self._solid.imprint(tool._solid))

    def arrange_self_intersections(self):
        """Partition NURBS self-crossings while keeping distinct UV branches.

        Supports transverse nonswept charts and regular translated tangencies.
        Curved trims and all regions remain, including artificial chart cuts.
        Unresolved contacts raise ValueError. This is not a clearance proof.
        """
        return Sheet(self._solid.arrange_self_intersections())

    def certify_injective(self):
        """Continuous support proof: 'certified' or 'unresolved', never a mesh test."""
        return "certified" if self._solid.certify_injective() else "unresolved"

    def self_intersections(self, chord=0.01):
        """Global faceted crossing/contact report; not a continuous certificate."""
        return _intersection_report(self._solid, chord)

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
    """Sew complete or partial matching edges; Sheet if open, Shape if closed."""
    native = _native.sew([s._solid for s in sheets])
    return Sheet(native) if isinstance(native, _native.Sheet) else Shape(native)


def _intersection_report(native, chord):
    triangles, candidates, pairs = native.self_intersections(chord)
    return {"chord": chord, "triangles": triangles, "candidate_pairs": candidates,
            "intersections": [{"faces": faces, "point": point} for faces, point in pairs],
            "continuous_certificate": False}


def fillet_sheets(first, second, radius, side=-1):
    """Exact rolling-cylinder sheet between convex planar sheets.

    side=-1 rolls behind both oriented faces; +1 rolls in front. Contact
    rails must fit their straight-sided trims. Source sheets are unchanged.
    """
    return Sheet(_native.Sheet.fillet_between(first._solid, second._solid, radius, side))


def blend_sheets(first, first_edge, second, second_edge, length=1.0, continuity=2):
    """Fit a G1/G2 bridge from boundary-edge indices and incident support jets.

    length is the transverse endpoint handle length in model units. G2 uses
    analytic or NURBS support curvature. Boundary residuals are sampled; sources are unchanged.
    """
    return Sheet(_native.Sheet.blend_between(first._solid, first_edge, second._solid, second_edge, length, continuity))


def arrange_sheets(sheets):
    """Split each sheet with the others; preserve input order and all regions.

    Native curves and UV loops are used. This is not a global certificate or
    automatic removal of intersecting regions. Single-chart self-crossings
    remain unsupported.
    """
    return [Sheet(s) for s in _native.Sheet.arrange([s._solid for s in sheets])]
