"""Independent, build123d-inspired builders backed by OpenKernel. Angles are degrees."""
from __future__ import annotations
from contextvars import ContextVar
from dataclasses import dataclass
from enum import Enum
import math
from pathlib import Path
from . import _native

__version__ = "0.1.0"

class Mode(Enum):
    ADD = "add"
    SUBTRACT = "sub"
    INTERSECT = "and"
    PRIVATE = "private"

class Axis(Enum):
    X = (1., 0., 0.)
    Y = (0., 1., 0.)
    Z = (0., 0., 1.)

class GeomType(Enum):
    PLANE = "PLANE"
    CYLINDER = "CYLINDER"
    SPHERE = "SPHERE"
    CONE = "CONE"
    TORUS = "TORUS"
    LINE = "LINE"
    CIRCLE = "CIRCLE"
    SPLINE = "SPLINE"
    OTHER = "OTHER"


def _point(p):
    p = tuple(float(x) for x in p)
    if len(p) == 2:
        p += (0.,)
    if len(p) != 3 or not all(math.isfinite(x) for x in p):
        raise ValueError("expected a finite 2D or 3D point")
    return p


def _add(a, b):
    return tuple(x+y for x, y in zip(a, b))


def _dot(a, b):
    return sum(x*y for x, y in zip(a, b))


@dataclass(frozen=True)
class Plane:
    origin: tuple = (0., 0., 0.)
    x_dir: tuple = (1., 0., 0.)
    normal: tuple = (0., 0., 1.)

    def __post_init__(self):
        for key in ("origin", "x_dir", "normal"):
            object.__setattr__(self, key, _point(getattr(self, key)))
        if abs(_dot(self.x_dir, self.normal)) > 1e-9 or any(abs(_dot(v, v)-1) > 1e-9 for v in (self.x_dir, self.normal)):
            raise ValueError("plane axes must be perpendicular unit vectors")

    def offset(self, amount):
        return Plane(_add(self.origin, tuple(amount*x for x in self.normal)), self.x_dir, self.normal)

    def point(self, p):
        x, y, z = _point(p)
        a, b = self.normal, self.x_dir
        y_dir = (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])
        return tuple(o+x*u+y*v+z*w for o, u, v, w in zip(self.origin, self.x_dir, y_dir, self.normal))

Plane.XY = Plane()
Plane.XZ = Plane(normal=(0., -1., 0.))
Plane.YZ = Plane(x_dir=(0., 1., 0.), normal=(1., 0., 0.))

_builders = ContextVar("openkernel_builders", default=())
_locations = ContextVar("openkernel_locations", default=((0., 0., 0.),))

@dataclass(frozen=True)
class MassProperties:
    volume: float
    area: float
    center: tuple
    inertia: tuple

@dataclass(frozen=True)
class Entity:
    owner: Shape
    index: int
    kind: GeomType
    center: tuple
    direction: tuple
    is_face: bool
    radii: tuple = ()

    @property
    def radius(self):
        """The radius of a circle, a cylinder or a sphere; None for the rest.

        A torus has two, major and minor, in `radii`.
        """
        return self.radii[0] if len(self.radii) == 1 else None

class ShapeList(list):
    def sort_by(self, axis=Axis.Z):
        return ShapeList(sorted(self, key=lambda e: _dot(e.center, axis.value)))

    def filter_by(self, criterion):
        if isinstance(criterion, GeomType):
            return ShapeList(e for e in self if e.kind == criterion)
        if isinstance(criterion, Axis):
            return ShapeList(e for e in self if abs(abs(_dot(e.direction, criterion.value))-1) < 1e-6)
        if callable(criterion):
            return ShapeList(e for e in self if criterion(e))
        raise TypeError("filter_by expects Axis, GeomType, or predicate")

    def __getitem__(self, key):
        result = super().__getitem__(key)
        return ShapeList(result) if isinstance(key, slice) else result

class Shape:
    def __init__(self, solid):
        self._solid = solid

    def __add__(self, other):
        return Shape(self._solid.boolean(other._solid, "add"))

    def __sub__(self, other):
        return Shape(self._solid.boolean(other._solid, "sub"))

    def __and__(self, other):
        return Shape(self._solid.boolean(other._solid, "and"))

    def moved(self, offset):
        return Shape(self._solid.moved(_point(offset)))

    def rotate(self, axis, angle, origin=(0, 0, 0)):
        return Shape(self._solid.rotated(_point(origin), axis.value, angle))

    def mass_properties(self):
        return MassProperties(*self._solid.mass())

    @property
    def volume(self):
        return self.mass_properties().volume

    @property
    def area(self):
        return self.mass_properties().area

    @property
    def center(self):
        return self.mass_properties().center

    def problems(self):
        """Why the shape is not a single manifold solid with complete edges.

        A list of sentences: faults in how the boundary fits together, places
        where the shape is pinched to an edge or a point, separate lumps, and
        edges without all of their geometry. Empty when there are none.
        """
        return self._solid.faults()

    def is_valid(self):
        """Whether the shape is one manifold solid with complete edge geometry."""
        return not self.problems()

    def _entities(self, faces):
        return ShapeList(Entity(self, i, GeomType(k), tuple(c), tuple(d), faces, tuple(r))
                         for i, k, c, d, r in self._solid.entities(faces))

    def faces(self):
        return self._entities(True)

    def edges(self):
        return self._entities(False)

    def tessellate(self, tolerance=0.1, angular_tolerance=15):
        """Return (vertices Nx3, triangle indices Mx3), without optional dependencies."""
        return self._solid.mesh(tolerance, angular_tolerance)

    def to_trimesh(self, tolerance=0.1):
        import trimesh
        vertices, faces = self.tessellate(tolerance)
        return trimesh.Trimesh(vertices=vertices, faces=faces, process=False)

    def to_ocp(self):
        """Optional STEP bridge for ocp_vscode.show; requires cadquery-ocp."""
        from tempfile import TemporaryDirectory
        from OCP.STEPControl import STEPControl_Reader
        from OCP.IFSelect import IFSelect_RetDone
        with TemporaryDirectory(prefix="openkernel-") as directory:
            path = export_step(self, Path(directory) / "shape.step")
            reader = STEPControl_Reader()
            if reader.ReadFile(str(path)) != IFSelect_RetDone or not reader.TransferRoots():
                raise ValueError("OCP could not import OpenKernel STEP geometry")
            shape = reader.OneShape()
            if shape.IsNull():
                raise ValueError("OCP imported an empty shape")
            return shape

    def _repr_html_(self):
        import plotly.graph_objects as go
        vertices, faces = self.tessellate()
        x, y, z = zip(*vertices)
        i, j, k = zip(*faces)
        return go.Figure(go.Mesh3d(x=x, y=y, z=z, i=i, j=j, k=k)).to_html(full_html=False, include_plotlyjs="cdn")

    def self_intersections(self, chord=0.01):
        """Global faceted crossing/contact report; not a continuous certificate."""
        from .sheets import _intersection_report
        return _intersection_report(self._solid, chord)

    def export_step(self, path, unit="mm"):
        return export_step(self, path, unit)

    def export_xt(self, path):
        return export_xt(self, path)

    def export_stl(self, path, tolerance=0.1):
        return export_stl(self, path, tolerance)

class BuildPart:
    def __init__(self, mode=Mode.ADD):
        self.part = None
        self.mode = mode
        self.pending = []

    def __enter__(self):
        self._token = _builders.set(_builders.get() + (self,))
        return self

    def __exit__(self, exc_type, exc, tb):
        _builders.reset(self._token)
        if exc_type is None and self.part is not None:
            _insert(self.part, self.mode, locate=False)

    def faces(self):
        return self.part.faces()

    def edges(self):
        return self.part.edges()

class BuildSketch:
    def __init__(self, plane=Plane.XY):
        self.plane = plane
        self.profiles = []

    def __enter__(self):
        self._token = _builders.set(_builders.get() + (self,))
        return self

    def __exit__(self, exc_type, exc, tb):
        _builders.reset(self._token)
        parent = _builders.get()
        if exc_type is None and parent and isinstance(parent[-1], BuildPart):
            parent[-1].pending.extend(self.profiles)

    @property
    def sketch(self):
        if len(self.profiles) != 1:
            raise ValueError("sketch has multiple outlines; use profiles explicitly")
        return self.profiles[0]

class BuildLine(BuildSketch):
    @property
    def line(self):
        return self.sketch

class Locations:
    def __init__(self, *points):
        if not points:
            raise ValueError("Locations needs at least one point")
        self.points = tuple(_point(p) for p in points)

    def __enter__(self):
        self._token = _locations.set(tuple(_add(a, b) for a in _locations.get() for b in self.points))
        return self

    def __exit__(self, *exc):
        _locations.reset(self._token)

class GridLocations(Locations):
    def __init__(self, x_spacing, y_spacing, x_count, y_count):
        if x_count < 1 or y_count < 1:
            raise ValueError("pattern counts must be positive")
        super().__init__(*((i*x_spacing, j*y_spacing, 0) for i in range(x_count) for j in range(y_count)))

class PolarLocations(Locations):
    def __init__(self, radius, count, start_angle=0):
        if count < 1:
            raise ValueError("pattern count must be positive")
        super().__init__(*((radius*math.cos(math.radians(start_angle+360*i/count)), radius*math.sin(math.radians(start_angle+360*i/count)), 0) for i in range(count)))


def _insert(shape, mode=Mode.ADD, locate=True):
    shapes = [shape.moved(p) for p in _locations.get()] if locate else [shape]
    combined = shapes[0]
    for s in shapes[1:]:
        combined = combined + s
    stack = _builders.get()
    if stack and isinstance(stack[-1], BuildPart) and mode != Mode.PRIVATE:
        b = stack[-1]
        if b.part is None:
            if mode != Mode.ADD:
                raise ValueError("start a part with additive geometry")
            b.part = combined
        else:
            b.part = Shape(b.part._solid.boolean(combined._solid, mode.value))
    return combined


def _primitive(kind, dims, mode):
    return _insert(Shape(_native.primitive(kind, dims)), mode)


def Box(length, width, height, mode=Mode.ADD):
    """Box from (0,0,0) to (length,width,height)."""
    return _primitive("box", [length, width, height], mode)


def Cylinder(radius, height, mode=Mode.ADD):
    return _primitive("cylinder", [radius, height], mode)


def Sphere(radius, mode=Mode.ADD):
    return _primitive("sphere", [radius], mode)


def Cone(bottom_radius, top_radius, height, mode=Mode.ADD):
    return _primitive("cone", [bottom_radius, top_radius, height], mode)


def Torus(major_radius, minor_radius, mode=Mode.ADD):
    return _primitive("torus", [major_radius, minor_radius], mode)

class Sketch:
    def __init__(self, kind, points, plane=Plane.XY, radius=0):
        self.kind, self.points, self.plane, self.radius = kind, tuple(map(_point, points)), plane, radius
        self._outline = _native.outline(kind, [plane.point(p) for p in self.points], plane.normal, radius)

    def moved(self, offset):
        plane = Plane(_add(self.plane.origin, _point(offset)), self.plane.x_dir, self.plane.normal)
        return Sketch(self.kind, self.points, plane, self.radius)


def _sketch(kind, points, radius=0, plane=None):
    stack = _builders.get()
    builder = stack[-1] if stack and isinstance(stack[-1], BuildSketch) else None
    plane = plane or (builder.plane if builder else Plane.XY)
    sketches = [Sketch(kind, points, plane, radius).moved(p) for p in _locations.get()]
    if builder:
        builder.profiles.extend(sketches)
    return sketches[0] if len(sketches) == 1 else sketches


def Rectangle(width, height, plane=None):
    if width <= 0 or height <= 0:
        raise ValueError("rectangle dimensions must be positive")
    return _sketch("polygon", [(-width/2, -height/2), (width/2, -height/2), (width/2, height/2), (-width/2, height/2)], plane=plane)


def Circle(radius, plane=None):
    return _sketch("circle", [(0, 0)], radius, plane)


def Polygon(*points, plane=None):
    return _sketch("polygon", points, plane=plane)


def Spline(*points, plane=None):
    """Interpolate points with a cubic spline; repeat the first point to close."""
    return _sketch("spline", points, plane=plane)


def _profiles(profile):
    if profile is not None:
        if isinstance(profile, BuildSketch):
            return profile.profiles
        return list(profile) if isinstance(profile, (list, tuple)) else [profile]
    stack = _builders.get()
    if not stack or not isinstance(stack[-1], BuildPart) or not stack[-1].pending:
        raise ValueError("provide a sketch or create one inside BuildPart")
    return stack[-1].pending[:]


def _consume(profile):
    if profile is None:
        _builders.get()[-1].pending.clear()


def extrude(profile=None, amount=1, mode=Mode.ADD):
    sketches = _profiles(profile)
    result = None
    for s in sketches:
        shape = Shape(s._outline.extrude(tuple(amount*x for x in s.plane.normal)))
        result = shape if result is None else result + shape
    if result is None:
        raise ValueError("no profiles")
    result = _insert(result, mode, locate=False)
    _consume(profile)
    return result


def revolve(profile=None, axis=Axis.Z, revolution_arc=360, origin=(0, 0, 0), mode=Mode.ADD):
    sketches = _profiles(profile)
    if len(sketches) != 1:
        raise ValueError("revolve requires one outline")
    result = _insert(Shape(sketches[0]._outline.revolve(_point(origin), axis.value, revolution_arc)), mode, locate=False)
    _consume(profile)
    return result


def loft(sections=None, mode=Mode.ADD):
    result = _insert(Shape(_native.loft([s._outline for s in _profiles(sections)])), mode, locate=False)
    _consume(sections)
    return result


def sweep(section, path, start=0, end=1, mode=Mode.ADD):
    if isinstance(path, BuildLine):
        path = path.line
    return _insert(Shape(section._outline.sweep(path._outline, start, end)), mode, locate=False)


def _feature(kind, selection, value, part=None, origin=(0, 0, 0), axis=Axis.Z):
    entities = [selection] if isinstance(selection, Entity) else list(selection)
    stack = _builders.get()
    builder = stack[-1] if stack and isinstance(stack[-1], BuildPart) else None
    owner = part or (entities[0].owner if entities else (builder.part if builder else None))
    if owner is None:
        raise ValueError("provide a part or a nonempty selection")
    if any(e.owner is not owner for e in entities):
        raise ValueError("selection belongs to another shape")
    if any(e.is_face != (kind in ("shell", "draft")) for e in entities):
        raise ValueError("incorrect entity type for feature")
    if kind in ("fillet", "chamfer", "draft") and not entities:
        raise ValueError("feature requires a nonempty selection")
    if builder and builder.part is not owner:
        raise ValueError("selection is stale or belongs to another part")
    result = Shape(owner._solid.feature(kind, [e.index for e in entities], value, _point(origin), axis.value))
    if builder:
        builder.part = result
    return result


def fillet(edges, radius):
    return _feature("fillet", edges, radius)


def chamfer(edges, length):
    return _feature("chamfer", edges, length)


def _on_edges(selection, apply, faces=()):
    edges = [selection] if isinstance(selection, Entity) else list(selection)
    if not edges:
        raise ValueError("feature requires a nonempty selection")
    stack = _builders.get()
    builder = stack[-1] if stack and isinstance(stack[-1], BuildPart) else None
    owner = edges[0].owner
    if any(e.owner is not owner for e in (*edges, *faces)):
        raise ValueError("selection belongs to another shape")
    if any(e.is_face for e in edges) or not all(f.is_face for f in faces):
        raise ValueError("incorrect entity type for feature")
    if builder and builder.part is not owner:
        raise ValueError("selection is stale or belongs to another part")
    result = Shape(apply(owner._solid, [e.index for e in edges]))
    if builder:
        builder.part = result
    return result


def blend(edges, face, on_face, on_other=None, section="elliptic", rho=None, points=None, weights=None):
    """Blend edges with a section that need not be an arc of a circle.

    The blend meets `face`, which must be beside every edge, `on_face` from the edge, and each
    edge's other face `on_other` from it (as far, if not given). `section` is "elliptic" (an arc
    of a circle between equal distances, and that circle stretched between unequal ones),
    "conic" with its `rho` between 0 and 1 (0.5 is a parabola), "curvature" (it leaves each face
    with the face's own curvature), or "bezier" with control `points`, and `weights` if it is
    rational, in the frame where (1, 0) is its end on `face`, (0, 1) its end on the other face
    and (0, 0) the corner between them.
    """
    if section not in ("elliptic", "conic", "curvature", "bezier"):
        raise ValueError("unknown blend section")
    if (section == "conic") != (rho is not None):
        raise ValueError("rho is given for a conic section and for no other")
    if (section == "bezier") != (points is not None) or (weights is not None and points is None):
        raise ValueError("control points are given for a bezier section and for no other")
    if not isinstance(face, Entity):
        raise ValueError("incorrect entity type for feature")
    other = on_face if on_other is None else on_other
    points = [tuple(map(float, p)) for p in points or ()]
    weights = [float(w) for w in weights or ()]
    rho = 0.5 if rho is None else rho
    return _on_edges(edges, lambda solid, ids: solid.blend(ids, face.index, on_face, other, section, rho, points, weights), (face,))


def _graded(kind, edge, radii, start):
    def apply(solid, ids):
        if len(ids) != 1:
            raise ValueError("a radius that changes along an edge is given for one edge")
        return solid.graded(kind, ids[0], tuple(map(float, radii)), _point(start))
    return _on_edges(edge, apply)


def tapered_fillet(edge, start_radius, end_radius, start):
    """Round one straight edge between flat faces with a radius that changes evenly along it.

    The radius is `start_radius` at the end of the edge nearer the point `start` and `end_radius`
    at its other end, and every section square to the edge is an arc of a circle. One radius may
    be zero: the round comes to a point there.

    Part of a circular edge that ends at flat faces is rounded the same way, the radius changing
    evenly with the angle round the edge's axis and every section through the axis an arc of a
    circle. That face is fitted, not exact, and neither radius may be zero.
    """
    return _graded("tapered", edge, (start_radius, end_radius), start)


def variable_fillet(edge, start_radius, end_radius, start):
    """Round one edge with balls whose radius changes along it: the faces they touch.

    The radius is `start_radius` at the end of the edge nearer the point `start` and `end_radius`
    at its other end. Sections square to the edge are not circles; see `tapered_fillet`.
    """
    return _graded("variable", edge, (start_radius, end_radius), start)


def eased_fillet(edges, radii):
    """Round a run of edges with a radius that changes along it, given at points of the run.

    The edges are straight ones between flat faces and arcs, each carrying on smoothly into the
    next, as round the rim of a pocket's floor; one straight edge is a run too. `radii` is a list
    of `(point, radius)`: a point is an end of an edge or lies along a straight one, and every end
    of every edge needs one. Between neighbouring points of a straight edge the radius changes
    evenly, and every section square to the edge is an arc of a circle. Round an arc the radius is
    the same at both ends. A run that is not closed ends where its edge meets faces square to it.
    """
    radii = list(radii)
    points = [_point(p) for p, _ in radii]
    sizes = [float(r) for _, r in radii]
    return _on_edges(edges, lambda solid, ids: solid.eased(ids, points, sizes))


def shell(part=None, thickness=1, openings=()):
    return _feature("shell", openings, thickness, part)


def draft(faces, angle, origin=(0, 0, 0), axis=Axis.Z):
    return _feature("draft", faces, angle, origin=origin, axis=axis)


def offset(obj, amount):
    """Offset solids or planar circles/convex polygons (miter corners)."""
    if isinstance(obj, Shape):
        return _feature("offset", [], amount, obj)
    if obj.kind == "circle":
        return Sketch("circle", obj.points, obj.plane, obj.radius+amount)
    if obj.kind != "polygon":
        raise NotImplementedError("spline sketch offsets are not yet supported")
    points = obj.points
    area = sum(p[0]*q[1]-q[0]*p[1] for p, q in zip(points, points[1:]+points[:1]))
    sign = 1 if area > 0 else -1
    lines = []
    for p, q in zip(points, points[1:]+points[:1]):
        dx, dy = q[0]-p[0], q[1]-p[1]
        length = math.hypot(dx, dy)
        lines.append(((p[0]+sign*amount*dy/length, p[1]-sign*amount*dx/length), (dx, dy)))
    out = []
    for (p, u), (q, v) in zip(lines[-1:]+lines[:-1], lines):
        cross = u[0]*v[1]-u[1]*v[0]
        if sign*cross <= 1e-12:
            raise ValueError("offset requires a strictly convex polygon")
        t = ((q[0]-p[0])*v[1]-(q[1]-p[1])*v[0])/cross
        out.append((p[0]+t*u[0], p[1]+t*u[1]))
    # Each displaced vertex must stay in all offset half-planes.
    for p in out:
        if any(sign*(d[0]*(p[1]-q[1])-d[1]*(p[0]-q[0])) < -1e-9 for q, d in lines):
            raise ValueError("offset collapses the polygon")
    return Sketch("polygon", out, obj.plane)


def export_step(shape, path, unit="mm"):
    """Export numeric coordinates with an explicit STEP length unit (mm, cm, m)."""
    prefixes = {"mm": ".MILLI.", "cm": ".CENTI.", "m": "$"}
    if unit not in prefixes:
        raise ValueError("STEP unit must be mm, cm, or m")
    text = shape._solid.text("step")
    # The native writer declares metres. Only the declaration changes: coordinates
    # and uncertainty are already expressed in the user's chosen modeling unit.
    if "SI_UNIT($,.METRE.)" not in text:
        raise ValueError("native STEP export has an unrecognized length unit")
    text = text.replace("SI_UNIT($,.METRE.)", f"SI_UNIT({prefixes[unit]},.METRE.)")
    Path(path).write_text(text)
    return Path(path)


def export_xt(shape, path):
    Path(path).write_text(shape._solid.text("xt"))
    return Path(path)


def export_stl(shape, path, tolerance=0.1):
    vertices, triangles = shape.tessellate(tolerance)
    with Path(path).open("w") as f:
        f.write("solid openkernel\n")
        for triangle in triangles:
            a, b, c = (vertices[i] for i in triangle)
            u, v = tuple(y-x for x, y in zip(a, b)), tuple(y-x for x, y in zip(a, c))
            n = (u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0])
            length = math.sqrt(_dot(n, n))
            normal = tuple(x/length for x in n) if length else (0., 0., 0.)
            f.write("facet normal %.17g %.17g %.17g\nouter loop\n" % normal)
            for i in triangle:
                f.write("vertex %.17g %.17g %.17g\n" % tuple(vertices[i]))
            f.write("endloop\nendfacet\n")
        f.write("endsolid openkernel\n")
    return Path(path)

__all__ = ["Axis", "Plane", "Mode", "GeomType", "Shape", "ShapeList", "Entity", "MassProperties", "Sketch", "BuildPart", "BuildSketch", "BuildLine", "Locations", "GridLocations", "PolarLocations", "Box", "Cylinder", "Sphere", "Cone", "Torus", "Rectangle", "Circle", "Polygon", "Spline", "extrude", "revolve", "loft", "sweep", "fillet", "chamfer", "blend", "tapered_fillet", "variable_fillet", "eased_fillet", "shell", "draft", "offset", "export_step", "export_xt", "export_stl"]

# Sheets have separate operations and never implicitly enter a solid builder.
from .sheets import Sheet, sew_sheets, fillet_sheets, blend_sheets, arrange_sheets
__all__ += ["Sheet", "sew_sheets", "fillet_sheets", "blend_sheets", "arrange_sheets"]
