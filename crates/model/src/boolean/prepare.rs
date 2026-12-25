//! A body made ready for geometric questions: where is this point on that
//! face, and is this point inside the body?

use super::table::Table;
use super::BooleanError;
use openkernel_geom::{intersect_curve_surface, Curve, Line, Surface};
use openkernel_math::{Aabb, Interval, Point3, Vec3};
use openkernel_topo::{Body, EdgeId, EdgePolyline, FaceId, FaceOutline, Sense, VertexId};
use std::cell::OnceCell;
use std::f64::consts::PI;

/// The greatest turn from one chord of an edge polyline to the next.
const OUTLINE_ANGLE: f64 = PI / 24.0;

/// An edge with its curve and the part of it the edge covers.
pub(crate) struct EdgeData<'a> {
    pub curve: &'a Curve,
    /// The parameter at the start vertex and at the end vertex.
    pub span: (f64, f64),
    pub ends: Option<[VertexId; 2]>,
    pub tolerance: f64,
    body: &'a Body,
    id: EdgeId,
    /// The edge as a polyline and how far the polyline strays from the
    /// curve, drawn when first asked for: most edges of a large body are
    /// far from where the other body is, and are never looked at.
    drawn: OnceCell<(EdgePolyline, f64)>,
}

/// The point of an edge nearest to some point.
pub(crate) struct Nearest {
    pub parameter: f64,
    pub point: Point3,
    pub distance: f64,
    /// The nearest point is an end of the edge.
    pub at_end: bool,
}

/// A face with its surface and its boundary in parameter space.
pub(crate) struct FaceData<'a> {
    pub id: FaceId,
    pub surface: &'a Surface,
    /// Whether the face normal is along the surface's natural normal.
    pub orientation: Sense,
    /// The boundary in parameter space, drawn when first asked for.
    outline: OnceCell<FaceOutline>,
    /// A box that holds the face.
    pub bounds: Aabb,
    /// Whether the box is the rough one, made from the boxes of the
    /// edges without drawing anything.
    rough: bool,
    /// Every fin of every loop, as its edge and its sense.
    pub fins: Vec<(EdgeId, Sense)>,
}

/// Where a point of a face's surface is relative to the face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Where {
    Inside,
    Outside,
    Boundary,
}

/// Where a point is relative to a solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Containment {
    Inside,
    Outside,
    /// On the face with this index.
    On(usize),
}

pub(crate) struct Prepared<'a> {
    pub body: &'a Body,
    pub faces: Vec<FaceData<'a>>,
    pub edges: Table<openkernel_topo::Edge, EdgeData<'a>>,
    pub bounds: Aabb,
    pub tolerance: f64,
}

impl EdgeData<'_> {
    fn drawn(&self) -> &(EdgePolyline, f64) {
        self.drawn.get_or_init(|| {
            let line = (self.body)
                .edge_polyline(self.id, f64::INFINITY, OUTLINE_ANGLE)
                .expect("an edge with a curve and bounded ends can be drawn");
            let sag = line
                .parameters
                .windows(2)
                .zip(line.points.windows(2))
                .map(|(t, p)| {
                    self.curve
                        .point(0.5 * (t[0] + t[1]))
                        .distance(p[0].lerp(p[1], 0.5))
                })
                .fold(0.0, f64::max);
            (line, sag)
        })
    }

    /// The edge as a polyline.
    pub fn line(&self) -> &EdgePolyline {
        &self.drawn().0
    }

    /// How far the polyline strays from the curve.
    pub fn sag(&self) -> f64 {
        if matches!(self.curve, Curve::Line(_)) {
            return 0.0;
        }
        self.drawn().1
    }

    /// Points of the edge, and how far the edge can be from the box
    /// round them.
    fn hull(&self) -> (Vec<Point3>, f64) {
        if matches!(self.curve, Curve::Line(_)) {
            let ends = vec![self.curve.point(self.span.0), self.curve.point(self.span.1)];
            return (ends, self.tolerance);
        }
        (self.line().points.clone(), self.sag() + self.tolerance)
    }

    /// The parameter interval of the edge, low end first.
    pub fn interval(&self) -> Interval {
        Interval::new(self.span.0.min(self.span.1), self.span.0.max(self.span.1))
    }

    /// The point of the edge nearest to `p`, for a point near the edge.
    pub fn nearest(&self, p: Point3) -> Nearest {
        let interval = self.interval();
        let mut t = self.curve.parameter_of(p);
        if let Some(period) = self.curve.range().period() {
            t = interval.low + (t - interval.low).rem_euclid(period);
        }
        let at = |t: f64| {
            let point = self.curve.point(t);
            (t, point, point.distance(p))
        };
        if t >= interval.low && t <= interval.high {
            let (parameter, point, distance) = at(t);
            return Nearest {
                parameter,
                point,
                distance,
                at_end: false,
            };
        }
        let (low, high) = (at(interval.low), at(interval.high));
        let (parameter, point, distance) = if low.2 <= high.2 { low } else { high };
        Nearest {
            parameter,
            point,
            distance,
            at_end: true,
        }
    }

    /// The direction the edge runs in at a parameter of its curve.
    pub fn direction(&self, t: f64) -> Vec3 {
        let tangent = self.curve.derivs(t).d1;
        if self.span.1 >= self.span.0 {
            tangent
        } else {
            -tangent
        }
    }
}

impl<'a> Prepared<'a> {
    /// A body with a box drawn accurately round every face.
    pub fn new(body: &'a Body, tolerance: f64) -> Result<Prepared<'a>, BooleanError> {
        let mut made = Prepared::rough(body, tolerance)?;
        made.refine(None)?;
        Ok(made)
    }

    /// Two bodies that are to be set against each other. A face whose
    /// rough box is clear of everything of the other body keeps that box:
    /// nothing of it is drawn unless something asks for it later.
    pub fn pair(
        a: &'a Body,
        b: &'a Body,
        tolerance: f64,
    ) -> Result<[Prepared<'a>; 2], BooleanError> {
        let mut made = [
            Prepared::rough(a, tolerance)?,
            Prepared::rough(b, tolerance)?,
        ];
        let boxes = [made[0].bounds, made[1].bounds];
        made[0].refine(Some(&boxes[1]))?;
        made[1].refine(Some(&boxes[0]))?;
        Ok(made)
    }

    /// The body with rough boxes round the faces that have them.
    fn rough(body: &'a Body, tolerance: f64) -> Result<Prepared<'a>, BooleanError> {
        let mut edges = Table::with_capacity(body.edges().count());
        for id in body.edges() {
            let (curve, _) = body.edge_curve(id).ok_or(BooleanError::MissingGeometry)?;
            let interval = body
                .edge_interval(id)
                .ok_or(BooleanError::MissingGeometry)?;
            if !(interval.end - interval.start).is_finite() {
                return Err(BooleanError::MissingGeometry);
            }
            edges.push(
                id,
                EdgeData {
                    curve,
                    span: (interval.start, interval.end),
                    ends: body.edge_ends(id),
                    tolerance: body.edge_tolerance(id).max(tolerance),
                    body,
                    id,
                    drawn: OnceCell::new(),
                },
            );
        }
        let mut faces = Vec::new();
        for id in body.faces() {
            let face = body.face(id);
            let surface = face
                .surface
                .and_then(|s| body.surface(s).def.as_basic())
                .ok_or(BooleanError::MissingGeometry)?;
            let orientation = body
                .face_orientation(id)
                .ok_or(BooleanError::MissingGeometry)?;
            let fins: Vec<(EdgeId, Sense)> = face
                .loops
                .iter()
                .flat_map(|&l| body.loop_(l).fins())
                .map(|&fin| (body.fin(fin).edge, body.fin(fin).sense))
                .collect();
            let mut data = FaceData {
                id,
                surface,
                orientation,
                outline: OnceCell::new(),
                bounds: Aabb {
                    min: Point3::ZERO,
                    max: Point3::ZERO,
                },
                rough: true,
                fins,
            };
            match rough_bounds(&data, &edges, tolerance) {
                Some(bounds) => data.bounds = bounds,
                None => {
                    data.bounds = face_bounds(body, &data, &edges, tolerance)?;
                    data.rough = false;
                }
            }
            faces.push(data);
        }
        let mut made = Prepared {
            body,
            faces,
            edges,
            bounds: Aabb {
                min: Point3::ZERO,
                max: Point3::ZERO,
            },
            tolerance,
        };
        made.bounds = made.whole()?;
        Ok(made)
    }

    /// The box round every face's box.
    fn whole(&self) -> Result<Aabb, BooleanError> {
        let mut corners = (self.faces.iter()).flat_map(|f| [f.bounds.min, f.bounds.max]);
        let first = corners.next().ok_or(BooleanError::NotSolid)?;
        Ok(corners.fold(
            Aabb {
                min: first,
                max: first,
            },
            Aabb::including,
        ))
    }

    /// Draws an accurate box round every face that has only a rough one
    /// and whose rough one comes within reach of `other`, or round every
    /// such face when there is no `other`.
    fn refine(&mut self, other: Option<&Aabb>) -> Result<(), BooleanError> {
        let margin = self.tolerance;
        let reaches = |held: &Aabb| {
            other.map_or(true, |other| {
                (0..3).all(|d| {
                    held.min[d] <= other.max[d] + margin && other.min[d] <= held.max[d] + margin
                })
            })
        };
        for index in 0..self.faces.len() {
            if self.faces[index].rough && reaches(&self.faces[index].bounds) {
                let bounds =
                    face_bounds(self.body, &self.faces[index], &self.edges, self.tolerance)?;
                let face = &mut self.faces[index];
                (face.bounds, face.rough) = (bounds, false);
            }
        }
        self.bounds = self.whole()?;
        Ok(())
    }

    /// The boundary of a face in the parameter space of its surface.
    pub fn outline(&self, face: usize) -> &FaceOutline {
        outline_of(self.body, &self.faces[face], &self.edges)
    }

    /// What is known to hold a face, found from the face's geometry rather
    /// than drawn: for a planar face with straight edges and arcs, those; for
    /// a face on a cylinder, a cone or a torus, the surface over the
    /// parameters its outline reaches; for a face on a spline surface, the
    /// surface's control points, among which the whole of it lies. `None`
    /// for other faces, or if the box of what was found does not hold every
    /// edge of the face.
    pub fn hold(&self, face: usize) -> Option<Hold> {
        let data = &self.faces[face];
        let hold = match data.surface {
            Surface::Plane(plane) => {
                let (mut ends, mut arcs) = (Vec::new(), Vec::new());
                for (edge, _) in &data.fins {
                    let held = &self.edges[edge];
                    let (from, to) = held.span;
                    ends.push([held.curve.point(from), held.curve.point(to)]);
                    let (centre, radial) = match held.curve {
                        Curve::Line(_) => continue,
                        Curve::Circle(c) => {
                            (c.centre, [c.x_axis * c.radius, c.y_axis() * c.radius])
                        }
                        Curve::Ellipse(e) => (
                            e.centre,
                            [e.x_axis * e.major_radius, e.y_axis() * e.minor_radius],
                        ),
                        _ => return None,
                    };
                    arcs.push((centre, radial, (from.min(to), from.max(to))));
                }
                if ends.is_empty() {
                    return None;
                }
                Hold::Flat {
                    ends,
                    arcs,
                    normal: plane.normal,
                }
            }
            Surface::Cylinder(_) | Surface::Cone(_) | Surface::Torus(_) => self.swept(face)?,
            Surface::Nurbs(net) => {
                let (rows, columns) = net.counts();
                Hold::Net {
                    points: net.points().to_vec(),
                    corners: [0, columns - 1, (rows - 1) * columns].map(|i| net.points()[i]),
                }
            }
            _ => return None,
        };
        let spans = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| hold.extent(way));
        let size = Vec3::new(
            spans[0].1 - spans[0].0,
            spans[1].1 - spans[1].0,
            spans[2].1 - spans[2].0,
        )
        .norm();
        let slack = 1e-9 * (1.0 + size) + self.tolerance;
        ([Vec3::X, Vec3::Y, Vec3::Z].iter().zip(spans))
            .all(|(&way, span)| self.within(face, way, span, slack))
            .then_some(hold)
    }

    /// Whether every edge of a face keeps within `span` along `way`, give
    /// or take `slack` and how far the edge may be from where it is drawn.
    pub fn within(&self, face: usize, way: Vec3, span: (f64, f64), slack: f64) -> bool {
        self.faces[face].fins.iter().all(|(edge, _)| {
            let (points, by) = self.edges[edge].hull();
            points.iter().all(|&p| {
                let along = p.dot(way);
                along >= span.0 - slack - by && along <= span.1 + slack + by
            })
        })
    }

    /// A cylinder, cone or torus over the parameters a face's outline
    /// reaches. Each is a circle in `u` about its axis carried by `v`: a
    /// point is `centre + ρ(v) e(u) + h(v) A`, so the face is held by the
    /// arc of `e` scaled by the least and greatest `ρ` and moved by the
    /// least and greatest `h`.
    fn swept(&self, face: usize) -> Option<Hold> {
        let data = &self.faces[face];
        let (centre, axis) = match data.surface {
            Surface::Cylinder(c) => (c.point, c.axis),
            Surface::Cone(c) => (c.point, c.axis),
            Surface::Torus(t) => (t.centre, t.axis),
            _ => return None,
        };
        let outline = self.outline(face);
        let bounds = outline.reach()?;
        let (low, high) = (
            outline.surface_uv([bounds[0][0], bounds[1][0]]),
            outline.surface_uv([bounds[0][1], bounds[1][1]]),
        );
        let (u0, u1) = (low.0.min(high.0), low.0.max(high.0));
        let (v0, v1) = (low.1.min(high.1), low.1.max(high.1));
        if ![u0, u1, v0, v1].iter().all(|t| t.is_finite()) {
            return None;
        }
        let at = |u: f64, v: f64| data.surface.derivs(u, v).point;
        // ρ and h along v, at u = 0.
        let split = |p: Point3| {
            let d = p - centre;
            let h = d.dot(axis);
            ((d - axis * h).norm(), h)
        };
        // Where ρ and h are greatest or least along v: at the ends, and for
        // a torus where its tube circle turns, found from its points a
        // quarter turn apart.
        let v_turns = match data.surface {
            Surface::Torus(t) => {
                let e = (at(0.0, 0.0) - centre) - axis * (at(0.0, 0.0) - centre).dot(axis);
                let e = e.normalized()?;
                let tube = centre + e * t.major_radius;
                let (a, b) = (at(0.0, 0.0) - tube, at(0.0, 0.5 * PI) - tube);
                let mut found = vec![v0, v1];
                for (p, q) in [(a.dot(e), b.dot(e)), (a.dot(axis), b.dot(axis))] {
                    let first = q.atan2(p);
                    for k in -6..=6 {
                        let v = first + k as f64 * PI;
                        if v > v0 && v < v1 {
                            found.push(v);
                        }
                    }
                }
                found
            }
            _ => vec![v0, v1],
        };
        let (mut rho, mut height) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
        for &v in &v_turns {
            let (r, h) = split(at(0.0, v));
            rho = (rho.0.min(r), rho.1.max(r));
            height = (height.0.min(h), height.1.max(h));
        }
        let unit = |u: f64| {
            let d = at(u, v_turns[0]) - centre;
            (d - axis * d.dot(axis)).normalized()
        };
        Some(Hold::Swept {
            centre,
            axis,
            radial: [unit(0.0)?, unit(0.5 * PI)?],
            turn: (u0, u1),
            rho,
            height,
        })
    }

    /// The part of a face's surface parameters that holds the face.
    pub fn window(&self, face: usize) -> [Interval; 2] {
        let data = &self.faces[face];
        let natural = [
            data.surface.u_range().interval,
            data.surface.v_range().interval,
        ];
        let outline = self.outline(face);
        let Some(mut bounds) = outline.reach() else {
            return natural;
        };
        // On a periodic support the face can occupy the complement of the
        // coordinate bounds of its loops (for example a toroidal band across
        // v = 0). No boundary crosses that complementary strip, so its
        // midpoint determines whether the trace window must include it.
        for k in 0..2 {
            if let Some(period) = outline.periods[k] {
                if bounds[k][1] - bounds[k][0] < period {
                    let mut middle = bounds.map(|b| 0.5 * (b[0] + b[1]));
                    middle[k] += 0.5 * period;
                    if outline.contains(middle) {
                        bounds[k][1] = bounds[k][0] + period;
                    }
                }
            }
        }
        let (low, high) = (
            outline.surface_uv([bounds[0][0], bounds[1][0]]),
            outline.surface_uv([bounds[0][1], bounds[1][1]]),
        );
        // A trace must stop outside the uncertainty band of a face's rims.
        // Relative chart padding alone can end inside a tolerant narrow face's
        // boundary band, making an exterior fragment look like a missing cut.
        let tolerance = data
            .fins
            .iter()
            .map(|(e, _)| self.edges[e].tolerance)
            .fold(self.tolerance, f64::max);
        let scales = match data.surface {
            Surface::Plane(_) => [1., 1.],
            Surface::Cylinder(c) => [c.radius, 1.],
            Surface::Cone(c) => {
                let slope = c.sin_half_angle / c.cos_half_angle;
                [
                    (c.radius + slope * low.1)
                        .min(c.radius + slope * high.1)
                        .max(0.),
                    (1. + slope * slope).sqrt(),
                ]
            }
            Surface::Sphere(s) => [
                s.radius
                    * low
                        .1
                        .abs()
                        .max(high.1.abs())
                        .min(std::f64::consts::FRAC_PI_2)
                        .cos(),
                s.radius,
            ],
            Surface::Torus(t) => [(t.major_radius - t.minor_radius).max(0.), t.minor_radius],
            _ => [f64::INFINITY; 2],
        };
        let widened = |k: usize, a: f64, b: f64| {
            let geometric = if scales[k] > 0. {
                4. * tolerance / scales[k]
            } else {
                natural[k].length()
            };
            let margin = (0.02 * (b - a).abs() + 1e-9).max(geometric.min(natural[k].length()));
            Interval::new(a.min(b) - margin, a.max(b) + margin)
        };
        [widened(0, low.0, high.0), widened(1, low.1, high.1)]
    }

    /// Where a point of the face's surface is relative to the face.
    pub fn locate(&self, face: usize, p: Point3) -> Where {
        let data = &self.faces[face];
        let mut best: Option<(Nearest, EdgeId, Sense)> = None;
        for &(edge, sense) in &data.fins {
            let nearest = self.edges[&edge].nearest(p);
            if best
                .as_ref()
                .map_or(true, |(held, _, _)| nearest.distance < held.distance)
            {
                best = Some((nearest, edge, sense));
            }
        }
        if let Some((nearest, edge, sense)) = best {
            let held = &self.edges[&edge];
            if nearest.distance <= held.tolerance {
                return Where::Boundary;
            }
            // Close to a curved edge the polyline cannot be trusted. The
            // nearest point of the boundary settles it: the face is on
            // the left of its fins.
            if nearest.distance <= 4.0 * held.sag() && !nearest.at_end {
                let uses = data.fins.iter().filter(|(e, _)| *e == edge).count();
                if uses > 1 {
                    return Where::Inside;
                }
                if let Some(normal) = data.surface.normal_near(nearest.point) {
                    let along = held.direction(nearest.parameter) * sense.sign();
                    let left = (normal * data.orientation.sign()).cross(along);
                    return if (p - nearest.point).dot(left) > 0.0 {
                        Where::Inside
                    } else {
                        Where::Outside
                    };
                }
            }
        }
        let (u, v) = data.surface.parameters_of(p);
        if self.outline(face).contains_surface_point(u, v) {
            Where::Inside
        } else {
            Where::Outside
        }
    }

    /// Whether a point is inside the solid, outside it or on its boundary.
    ///
    /// A ray is cast from the point and its crossings counted. A ray that
    /// grazes a face or passes through an edge is given up for another.
    pub fn contains(&self, p: Point3) -> Result<Containment, BooleanError> {
        self.contains_among(p, &|_| true)
    }

    /// As [`Prepared::contains`], for the solid bounded by only the faces
    /// that `counted` picks out by index.
    pub fn contains_among(
        &self,
        p: Point3,
        counted: &dyn Fn(usize) -> bool,
    ) -> Result<Containment, BooleanError> {
        // Directions unlikely to line up with anything.
        const RAYS: [[f64; 3]; 6] = [
            [0.577_215_664_9, 0.301_529_995_7, 0.693_847_180_6],
            [-0.414_213_562_4, 0.732_050_807_6, 0.236_067_977_5],
            [0.141_592_653_6, -0.718_281_828_5, 0.618_033_988_7],
            [-0.324_717_957_2, -0.202_056_903_2, -0.915_965_594_2],
            [0.834_626_841_7, 0.110_001_000_0, -0.261_497_212_8],
            [-0.123_456_789_1, 0.567_891_234_5, -0.987_654_321_2],
        ];
        let reach = self.bounds.min.distance(self.bounds.max)
            + p.distance(self.bounds.min.lerp(self.bounds.max, 0.5));
        let near = 2.0 * self.tolerance;
        'rays: for ray in RAYS {
            let direction = Vec3::new(ray[0], ray[1], ray[2])
                .normalized()
                .expect("the rays are not zero");
            let line: Curve = Line::new(p, direction)
                .map_err(|_| BooleanError::MissingGeometry)?
                .into();
            let span = Interval::new(-near, reach);
            let mut crossings = 0;
            for (index, face) in self.faces.iter().enumerate() {
                if !counted(index) || !ray_meets_box(p, direction, &face.bounds, near) {
                    continue;
                }
                let meeting = intersect_curve_surface(&line, span, face.surface, self.tolerance);
                if meeting.lies_on {
                    continue 'rays;
                }
                for t in meeting.parameters {
                    if t.abs() <= near {
                        if self.locate(index, p) != Where::Outside {
                            return Ok(Containment::On(index));
                        }
                        continue;
                    }
                    if t < 0.0 {
                        continue;
                    }
                    let hit = line.point(t);
                    match self.locate(index, hit) {
                        Where::Outside => {}
                        Where::Boundary => continue 'rays,
                        Where::Inside => {
                            let square = face
                                .surface
                                .normal_near(hit)
                                .map_or(0.0, |n| n.dot(direction).abs());
                            if square < 1e-4 {
                                continue 'rays;
                            }
                            crossings += 1;
                        }
                    }
                }
            }
            return Ok(if crossings % 2 == 1 {
                Containment::Inside
            } else {
                Containment::Outside
            });
        }
        Err(BooleanError::Unclassified)
    }
}

/// Whether the ray from `p` along `direction` passes through a box grown
/// by `margin`.
fn ray_meets_box(p: Point3, direction: Vec3, bounds: &Aabb, margin: f64) -> bool {
    let (mut enter, mut leave) = (-margin, f64::INFINITY);
    for axis in 0..3 {
        let (low, high) = (bounds.min[axis] - margin, bounds.max[axis] + margin);
        if direction[axis] == 0.0 {
            if p[axis] < low || p[axis] > high {
                return false;
            }
            continue;
        }
        let (a, b) = (
            (low - p[axis]) / direction[axis],
            (high - p[axis]) / direction[axis],
        );
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    enter <= leave
}

/// The boundary of a face in the parameter space of its surface, drawn
/// the first time it is asked for.
fn outline_of<'f>(
    body: &Body,
    face: &'f FaceData,
    edges: &Table<openkernel_topo::Edge, EdgeData>,
) -> &'f FaceOutline {
    face.outline.get_or_init(|| {
        body.face_outline_from(face.id, |edge| edges.get(&edge).map(EdgeData::line))
            .expect("a face with a surface and edges with curves has an outline")
    })
}

/// A box that holds a face, from the boxes of its edges alone, for the
/// faces that have one: a planar face is within the box of its edges, and
/// no point of a cylinder, a sphere or a torus is further from the edges
/// of its face than the surface is wide. On a cylinder that takes edges at
/// both ends of the face.
fn rough_bounds(
    face: &FaceData,
    edges: &Table<openkernel_topo::Edge, EdgeData>,
    tolerance: f64,
) -> Option<Aabb> {
    let reach = match face.surface {
        Surface::Plane(_) => 0.0,
        Surface::Cylinder(s) if face.fins.len() >= 2 => 2.0 * s.radius,
        Surface::Sphere(s) => 2.0 * s.radius,
        Surface::Torus(s) => 2.0 * (s.major_radius + s.minor_radius),
        _ => return None,
    };
    let mut held: Option<Aabb> = None;
    let mut slack = tolerance;
    for (edge, _) in &face.fins {
        let edge = &edges[edge];
        let around = edge.curve.box_over(edge.interval())?;
        slack = slack.max(edge.tolerance);
        held = Some(match held {
            Some(held) => held.including(around.min).including(around.max),
            None => around,
        });
    }
    let grow = Vec3::new(reach + slack, reach + slack, reach + slack);
    held.map(|held| Aabb {
        min: held.min - grow,
        max: held.max + grow,
    })
}

/// A box that holds a face: its edges, and for a curved surface a grid of
/// points across it, each grown by how far the face can be from them.
fn face_bounds(
    body: &Body,
    face: &FaceData,
    edges: &Table<openkernel_topo::Edge, EdgeData>,
    tolerance: f64,
) -> Result<Aabb, BooleanError> {
    let surface = face.surface;
    let grown = |points: &[Point3], by: f64| {
        let tight = Aabb::from_points(points.iter().copied())?;
        let grow = Vec3::new(by, by, by);
        Some(Aabb {
            min: tight.min - grow,
            max: tight.max + grow,
        })
    };
    // The edges are within their sag and tolerance of their polylines.
    let mut points: Vec<Point3> = Vec::new();
    let mut slack = tolerance;
    for (edge, _) in &face.fins {
        let (held, by) = edges[edge].hull();
        points.extend(held);
        slack = slack.max(by);
    }
    let mut bounds = grown(&points, slack);
    if !matches!(surface, Surface::Plane(_)) {
        const STEPS: usize = 8;
        let natural = [surface.u_range().interval, surface.v_range().interval];
        let outline = outline_of(body, face, edges);
        let spans = match outline.reach() {
            Some(bounds) => {
                let (a, b) = (
                    outline.surface_uv([bounds[0][0], bounds[1][0]]),
                    outline.surface_uv([bounds[0][1], bounds[1][1]]),
                );
                [
                    Interval::new(a.0.min(b.0), a.0.max(b.0)),
                    Interval::new(a.1.min(b.1), a.1.max(b.1)),
                ]
            }
            None => natural,
        };
        if !spans.iter().all(|s| s.length().is_finite()) {
            return Err(BooleanError::Unbounded);
        }
        let grid: Vec<Point3> = (0..=STEPS)
            .flat_map(|i| (0..=STEPS).map(move |j| (i, j)))
            .map(|(i, j)| {
                surface.point(
                    spans[0].at(i as f64 / STEPS as f64),
                    spans[1].at(j as f64 / STEPS as f64),
                )
            })
            .collect();
        // Within a cell of the grid the surface is no further from the
        // cell's corners, joined up straight, than an eighth of the square
        // of each step times the most the surface bends that way. Those
        // bends are radii: `u` is an angle on all of these, and so is `v`
        // on a sphere and a torus, while a cylinder and a cone are
        // straight in `v`.
        let (du, dv) = (
            spans[0].length() / STEPS as f64,
            spans[1].length() / STEPS as f64,
        );
        let from_axis = |point: Point3, axis: Vec3| {
            let most = |p: &Point3| {
                let offset = *p - point;
                (offset - axis * offset.dot(axis)).norm()
            };
            grid.iter().map(most).fold(0.0, f64::max)
        };
        let bulge = match surface {
            Surface::Cylinder(s) => Some(s.radius * du * du / 8.0),
            Surface::Cone(s) => Some(from_axis(s.point, s.axis) * du * du / 8.0),
            Surface::Sphere(s) => Some(s.radius * (du * du + dv * dv) / 8.0),
            Surface::Torus(s) => {
                Some(((s.major_radius + s.minor_radius) * du * du + s.minor_radius * dv * dv) / 8.0)
            }
            _ => None,
        };
        let by = match bulge {
            // The spans are those of the loops' polylines, which the true
            // edges may pass by as much as their sag, on either side.
            Some(bulge) => bulge + 2.0 * slack,
            // Any other surface: half the longest way across a cell.
            None => {
                let step = (0..STEPS)
                    .flat_map(|i| (0..STEPS).map(move |j| (i, j)))
                    .map(|(i, j)| {
                        let at = |i: usize, j: usize| grid[i * (STEPS + 1) + j];
                        at(i, j)
                            .distance(at(i + 1, j))
                            .max(at(i, j).distance(at(i, j + 1)))
                            .max(at(i + 1, j + 1).distance(at(i, j)))
                    })
                    .fold(0.0, f64::max);
                slack.max(0.5 * step)
            }
        };
        let across = grown(&grid, by).ok_or(BooleanError::Unbounded)?;
        bounds = Some(match bounds {
            Some(held) => Aabb {
                min: Vec3::new(
                    held.min.x.min(across.min.x),
                    held.min.y.min(across.min.y),
                    held.min.z.min(across.min.z),
                ),
                max: Vec3::new(
                    held.max.x.max(across.max.x),
                    held.max.y.max(across.max.y),
                    held.max.z.max(across.max.z),
                ),
            },
            None => across,
        });
    }
    bounds.ok_or(BooleanError::Unbounded)
}

/// What is known to hold a face: see [Prepared::hold].
#[derive(Clone)]
pub enum Hold {
    /// The ends of the edges of a planar face, those that are arcs, and the
    /// normal of its plane. An arc is the points `centre + radial[0] cos u +
    /// radial[1] sin u` with `u` in a turn.
    Flat {
        ends: Vec<[Point3; 2]>,
        arcs: Vec<(Point3, [Vec3; 2], (f64, f64))>,
        normal: Vec3,
    },
    /// The points `centre + ρ e(u) + h axis`, where `e(u)` is
    /// `radial[0] cos u + radial[1] sin u`, with `u` in `turn`, `ρ` in `rho`
    /// and `h` in `height`.
    Swept {
        centre: Point3,
        axis: Vec3,
        radial: [Vec3; 2],
        turn: (f64, f64),
        rho: (f64, f64),
        height: (f64, f64),
    },
    /// The control points of a spline surface, which lies among them, and
    /// three corners of their net: the first, and the far ones along its
    /// two directions.
    Net {
        points: Vec<Point3>,
        corners: [Point3; 3],
    },
}

impl Hold {
    /// The least and the greatest of `p · way` over what holds the face.
    pub fn extent(&self, way: Vec3) -> (f64, f64) {
        let span = |values: &[f64]| {
            (values.iter().copied()).fold((f64::MAX, f64::MIN), |s, x| (s.0.min(x), s.1.max(x)))
        };
        match self {
            Hold::Flat { ends, arcs, .. } => {
                let mut along: Vec<f64> = ends.iter().flatten().map(|p| p.dot(way)).collect();
                for (centre, radial, turn) in arcs {
                    // Where the arc turns back along the way.
                    let (a, b) = (radial[0].dot(way), radial[1].dot(way));
                    let first = b.atan2(a);
                    let mut u = first + ((turn.0 - first) / PI).ceil() * PI;
                    while u < turn.1 {
                        along.push(centre.dot(way) + a * u.cos() + b * u.sin());
                        u += PI;
                    }
                }
                span(&along)
            }
            Hold::Swept {
                centre,
                axis,
                radial,
                turn,
                rho,
                height,
            } => {
                // `e(u) · way` is a cos u + b sin u: greatest and least at
                // the ends of the turn and wherever it turns back between.
                let (a, b) = (radial[0].dot(way), radial[1].dot(way));
                let mut turns = vec![turn.0, turn.1];
                let first = b.atan2(a);
                for k in -6..=6 {
                    let u = first + k as f64 * PI;
                    if u > turn.0 && u < turn.1 {
                        turns.push(u);
                    }
                }
                let across: Vec<f64> = turns.iter().map(|u| a * u.cos() + b * u.sin()).collect();
                let across = span(&across);
                let out = span(&[
                    rho.0 * across.0,
                    rho.0 * across.1,
                    rho.1 * across.0,
                    rho.1 * across.1,
                ]);
                let up = span(&[height.0 * axis.dot(way), height.1 * axis.dot(way)]);
                let base = centre.dot(way);
                (base + out.0 + up.0, base + out.1 + up.1)
            }
            Hold::Net { points, .. } => {
                let along: Vec<f64> = points.iter().map(|p| p.dot(way)).collect();
                span(&along)
            }
        }
    }

    /// The same hold in parts that together hold the face, none turning
    /// more than a quarter of the way round its axis. A face that goes
    /// most of the way round lies to no one side of anything near it, but
    /// each part of it may.
    pub fn pieces(&self) -> Vec<Hold> {
        let Hold::Swept {
            centre,
            axis,
            radial,
            turn,
            rho,
            height,
        } = self
        else {
            return vec![self.clone()];
        };
        let count = ((turn.1 - turn.0) / (0.5 * PI)).ceil().max(1.0);
        if !count.is_finite() || count <= 1.0 {
            return vec![self.clone()];
        }
        let step = (turn.1 - turn.0) / count;
        (0..count as usize)
            .map(|k| Hold::Swept {
                centre: *centre,
                axis: *axis,
                radial: *radial,
                turn: (turn.0 + step * k as f64, turn.0 + step * (k + 1) as f64),
                rho: *rho,
                height: *height,
            })
            .collect()
    }

    /// Directions along which the face may be seen to lie to one side of
    /// another: its plane's normal and the ways across its edges, or its
    /// axis and the ways round it where its turn begins and ends.
    pub fn ways(&self) -> Vec<Vec3> {
        match self {
            Hold::Flat { ends, normal, .. } => {
                let mut ways = vec![*normal];
                ways.extend(
                    (ends.iter()).filter_map(|[a, b]| (*b - *a).cross(*normal).normalized()),
                );
                ways
            }
            Hold::Swept {
                axis, radial, turn, ..
            } => {
                let mut ways = vec![*axis];
                for u in [turn.0, turn.1] {
                    let e = radial[0] * u.cos() + radial[1] * u.sin();
                    ways.extend(axis.cross(e).normalized());
                }
                ways
            }
            Hold::Net { corners, .. } => {
                let [origin, across, along] = *corners;
                let sides = [across - origin, along - origin];
                let mut ways: Vec<Vec3> = sides.iter().filter_map(|s| s.normalized()).collect();
                ways.extend(sides[0].cross(sides[1]).normalized());
                ways
            }
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use openkernel_math::Frame;
    #[test]
    fn narrow_analytic_windows_clear_tolerant_rim_bands() {
        let mut bounded = [0; 2];
        for scale in [0.01, 1., 10.] {
            for tilted in [false, true] {
                for variant in 0..3 {
                    let ring = variant > 0;
                    let frame = if tilted {
                        Frame::from_z(Vec3::new(2., -3., 1.) * scale, Vec3::new(1., 2., 3.))
                            .unwrap()
                    } else {
                        Frame::world()
                    };
                    let initial = if ring {
                        crate::cylinder(&frame, 2. * scale, 4. * scale).unwrap()
                    } else {
                        crate::block(&frame, 8. * scale, 6. * scale, 10. * scale).unwrap()
                    };
                    let edge = initial.edges().nth(usize::from(variant == 2)).unwrap();
                    let mut body = crate::blend_edges(&initial, &[edge], 0.2 * scale).unwrap();
                    for edge in body.edges().collect::<Vec<_>>() {
                        let (curve, way) = body.edge_curve(edge).unwrap();
                        let span = body.edge_interval(edge).unwrap();
                        let curve: Curve = openkernel_geom::TrimmedCurve::new(
                            curve.clone(),
                            span.start.min(span.end),
                            span.start.max(span.end),
                        )
                        .unwrap()
                        .into();
                        for fin in body.edge(edge).fins.clone() {
                            let id = body.add_curve(curve.clone(), way * body.fin(fin).sense);
                            body.set_fin_curve(fin, Some(id));
                        }
                        body.set_edge_curve(edge, None);
                        body.set_edge_tolerance(edge, Some(0.01 * scale)).unwrap();
                    }
                    assert_eq!(openkernel_topo::check(&body), []);
                    let prepared = Prepared::new(&body, body.res_linear()).unwrap();
                    let face = prepared
                        .faces
                        .iter()
                        .position(|f| {
                            if ring {
                                matches!(f.surface, Surface::Torus(_))
                            } else {
                                matches!(f.surface, Surface::Cylinder(_))
                            }
                        })
                        .unwrap();
                    let window = prepared.window(face);
                    let surface = prepared.faces[face].surface;
                    let k = usize::from(ring);
                    if variant == 1 && !tilted {
                        assert!(window[1].length() >= std::f64::consts::TAU);
                    }
                    let range = if ring {
                        surface.v_range()
                    } else {
                        surface.u_range()
                    };
                    // A full periodic window wraps rather than ending at these coordinates.
                    if range
                        .period()
                        .is_some_and(|p| window[k].length() >= p * (1. - 1e-9))
                    {
                        continue;
                    }
                    bounded[usize::from(ring)] += 1;
                    for side in [0., 1.] {
                        let uv = if ring {
                            [window[0].at(0.371), window[1].at(side)]
                        } else {
                            [window[0].at(side), window[1].at(0.5)]
                        };
                        let point = surface.point(uv[0], uv[1]);
                        assert_eq!(
                            prepared.locate(face, point),
                            Where::Outside,
                            "scale={scale} tilted={tilted} ring={ring} side={side} window={window:?} reach={:?} surface={surface:?}", prepared.outline(face).reach()
                        );
                        let distance = prepared.faces[face]
                            .fins
                            .iter()
                            .map(|(e, _)| prepared.edges[e].nearest(point).distance)
                            .fold(f64::INFINITY, f64::min);
                        assert!(distance > 0.02 * scale, "{distance}");
                    }
                }
            }
        }
        assert!(bounded.iter().all(|n| *n > 0));
    }
}
