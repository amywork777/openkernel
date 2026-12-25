//! Region signatures for circular and intersection trims on a sphere. Euclidean and spherical
//! distances have the same nearest boundary point. Its directed edge or vertex
//! sector determines the side, without flattening small cuts into UV chords.
use super::arrange::{Arrangement, Use};
use super::trace::{chord, SAME_ANGLE};
use openkernel_geom::{Curve, Sphere, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::Sense;
use std::f64::consts::TAU;

pub(super) struct Classifier<'a> {
    arrangement: &'a Arrangement,
    sphere: &'a Sphere,
    orientation: Sense,
    loops: &'a [Vec<Use>],
}
impl<'a> Classifier<'a> {
    pub fn new(
        arrangement: &'a Arrangement,
        surface: &'a Surface,
        orientation: Sense,
        loops: &'a [Vec<Use>],
    ) -> Option<Self> {
        let Surface::Sphere(sphere) = surface else {
            return None;
        };
        Some(Self {
            arrangement,
            sphere,
            orientation,
            loops,
        })
    }

    fn normal(&self, p: Point3) -> Vec3 {
        (p - self.sphere.centre) / self.sphere.radius * self.orientation.sign()
    }

    fn inside(&self, ring: &[Use], point: Point3) -> Option<bool> {
        // Both uses of a seam cancel: it has no distinct left/right region.
        let boundary: Vec<_> = ring
            .iter()
            .filter(|u| !ring.contains(&u.reversed()))
            .collect();
        let (used, t, _) = boundary
            .iter()
            .map(|&&u| {
                let (t, d) = self.arrangement.pieces[u.piece].nearest(point);
                (u, t, d)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        let piece = &self.arrangement.pieces[used.piece];
        let interval = piece.interval();
        let at_vertex = piece
            .ends
            .filter(|_| t <= interval.low || t >= interval.high)
            .map(|ends| ends[usize::from((t - piece.span.1).abs() < (t - piece.span.0).abs())]);
        let Some(vertex) = at_vertex else {
            let q = piece.curve.point(t);
            let (_, along) = piece.start(used.forward);
            let left = self.normal(q).cross(piece.curve.derivative(t) * along);
            return Some((point - q).dot(left) > 0.);
        };
        let q = self.arrangement.vertices[vertex];
        let normal = self.normal(q);
        let mut outgoing = None;
        let mut incoming = None;
        for &&u in &boundary {
            let p = &self.arrangement.pieces[u.piece];
            let Some(mut ends) = p.ends else {
                continue;
            };
            if !u.forward {
                ends.reverse();
            }
            let (start, along) = p.start(u.forward);
            if ends[0] == vertex {
                let way = p.curve.derivative(start) * along;
                if outgoing.replace((way, u)).is_some() {
                    return None;
                }
            }
            if ends[1] == vertex {
                let (end, back) = p.start(!u.forward);
                let way = p.curve.derivative(end) * back;
                if incoming.replace((way, u.reversed())).is_some() {
                    return None;
                }
            }
        }
        let (out, into) = (outgoing?, incoming?);
        let direction = (point - q - normal * (point - q).dot(normal)).normalized()?;
        let turn = |from: Vec3, to: Vec3| normal.dot(from.cross(to)).atan2(from.dot(to));
        let sector = turn(out.0, into.0);
        if sector.abs() < SAME_ANGLE {
            // A cusp: the two leave the vertex the same way, as where a round
            // comes off a wall. All of the turn is on one side of them or
            // none of it is, and which is told by how they part further out.
            let pieces = [out.1, into.1].map(|u| (&self.arrangement.pieces[u.piece], u.forward));
            let reach = (pieces.iter())
                .map(|(p, _)| p.midpoint().distance(q))
                .fold(f64::INFINITY, f64::min);
            return [0.01, 0.1, 1.0].into_iter().find_map(|part| {
                let [a, b] = pieces.map(|(p, forward)| chord(p, forward, part * reach));
                let parted = turn(a, b);
                (parted.abs() >= SAME_ANGLE).then_some(parted < 0.0)
            });
        }
        Some(turn(out.0, direction).rem_euclid(TAU) < sector.rem_euclid(TAU))
    }

    pub fn supports(&self, ring: &[Use]) -> bool {
        let mut vertices = std::collections::BTreeSet::new();
        let mut boundary = ring
            .iter()
            .filter(|u| !ring.contains(&u.reversed()))
            .peekable();
        // Paired uses are a seam, with no distinct inside/outside region.
        boundary.peek().is_some()
            && boundary.all(|u| {
                let p = &self.arrangement.pieces[u.piece];
                matches!(p.curve.as_ref(), Curve::Circle(_) | Curve::Intersection(_))
                    && p.ends
                        .map_or(true, |ends| vertices.insert(ends[usize::from(!u.forward)]))
            })
    }

    pub fn side(&self, ring: &[Use], point: Point3) -> Option<i32> {
        self.inside(ring, point).map(i32::from)
    }

    pub fn left_point(&self, ring: &[Use]) -> Option<Point3> {
        for &used in ring {
            let piece = &self.arrangement.pieces[used.piece];
            if ring.contains(&used.reversed()) {
                continue;
            }
            for fraction in [0.419821271948366, 0.718346234, 0.211564879] {
                let t = piece.span.0 + (piece.span.1 - piece.span.0) * fraction;
                let q = piece.curve.point(t);
                let (_, along) = piece.start(used.forward);
                let left = self
                    .normal(q)
                    .cross(piece.curve.derivative(t) * along)
                    .normalized()?;
                // A ball clear of every other piece bounds a path that cannot
                // cross another trim. Restrict the step to that ball.
                let radius = match piece.curve.as_ref() {
                    Curve::Circle(circle) => circle.radius,
                    _ => {
                        let d = piece.curve.derivs(t);
                        d.d1.norm().powi(3) / d.d1.cross(d.d2).norm()
                    }
                };
                let room = self
                    .loops
                    .iter()
                    .flatten()
                    .filter(|u| u.piece != used.piece)
                    .map(|u| self.arrangement.pieces[u.piece].nearest(q).1)
                    .fold(self.sphere.radius.min(radius), f64::min);
                let step = 0.1 * room;
                // This witness only identifies a topological side. A short
                // trim can be smaller than model resolution; resolution still
                // governs the later physical containment sample. Require the
                // side witness to clear floating-point position uncertainty.
                let roundoff =
                    64. * f64::EPSILON * (self.sphere.centre.norm() + self.sphere.radius);
                if step <= roundoff {
                    continue;
                }
                let p = self.sphere.centre
                    + (q - self.sphere.centre + left * step).normalized()? * self.sphere.radius;
                if self.inside(ring, p) == Some(true) {
                    return Some(p);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod intersection_tests {
    use super::super::arrange::{Piece, Sources};
    use super::*;
    use openkernel_geom::{Circle, Cylinder, IntersectionCurve};
    use openkernel_math::Frame;
    use std::sync::Arc;

    #[test]
    fn thin_spherical_lenses_keep_both_sides_of_curved_trims() {
        for scale in [0.1, 10.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -2., 4.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                let r = scale;
                let radius = 100. * r;
                let centre = radius + 0.3 * r;
                let sphere =
                    Sphere::new(frame.point(0., 0., centre), radius, frame.z(), frame.x()).unwrap();
                let surface: Surface = sphere.into();
                let cylinder: Surface = Cylinder::new(frame.origin(), frame.x(), r, frame.z())
                    .unwrap()
                    .into();
                let xmax = (0.7 * r * (2. * radius - 0.7 * r)).sqrt();
                let umax = ((r * r + centre * centre - radius * radius) / (2. * centre * r)).acos();
                let points = (0..=1024)
                    .map(|i| {
                        let t = std::f64::consts::TAU * (i % 1024) as f64 / 1024.;
                        let u = umax * t.sin();
                        let x =
                            (4. * centre * r * ((umax + u) * 0.5).sin() * ((umax - u) * 0.5).sin())
                                .max(0.)
                                .sqrt()
                                * t.cos().signum();
                        frame.point(x, r * u.sin(), r * u.cos())
                    })
                    .collect();
                let curve = Curve::Intersection(
                    IntersectionCurve::new(cylinder.clone(), surface.clone(), points, true)
                        .unwrap(),
                );
                let curve = &curve;
                for inset in [0.01, 0.0001, 0.000001] {
                    let x = xmax * (1. - inset);
                    let z = (x * x + r * r + centre * centre - radius * radius) / (2. * centre);
                    let y = ((r - z) * (r + z)).sqrt();
                    let points = [frame.point(x, y, z), frame.point(x, -y, z)];
                    let circle: Curve = Circle::new(
                        frame.point(x, 0., centre),
                        frame.x(),
                        frame.z(),
                        (radius * radius - x * x).sqrt(),
                    )
                    .unwrap()
                    .into();
                    let arc = |c: &Curve, keep: &dyn Fn(Point3) -> bool| {
                        let p = c.range().period().unwrap();
                        let a = c.parameter_of(points[0]);
                        let b = a + (c.parameter_of(points[1]) - a).rem_euclid(p);
                        if keep(c.point(0.5 * (a + b))) {
                            (a, b)
                        } else {
                            (a, b - p)
                        }
                    };
                    let span = arc(curve, &|p| (p - frame.origin()).dot(frame.x()) > x);
                    let circular = arc(&circle, &|p| (p - frame.origin()).dot(frame.z()) < centre);
                    let mut a = Arrangement {
                        vertices: points.to_vec(),
                        ..Default::default()
                    };
                    for (c, span) in [(curve.clone(), span), (circle, circular)] {
                        a.pieces.push(Piece {
                            curve: Arc::new(c),
                            span,
                            ends: Some([0, 1]),
                            cut: true,
                            sources: Sources::default(),
                        });
                    }
                    let rings = vec![
                        vec![
                            Use {
                                piece: 0,
                                forward: true,
                            },
                            Use {
                                piece: 1,
                                forward: false,
                            },
                        ],
                        vec![
                            Use {
                                piece: 1,
                                forward: true,
                            },
                            Use {
                                piece: 0,
                                forward: false,
                            },
                        ],
                    ];
                    let groups = super::super::trace::group_loops(
                        &a,
                        &surface,
                        Sense::Positive,
                        &rings,
                        &[],
                        1e-9 * scale,
                    )
                    .unwrap();
                    assert_eq!(
                        groups.len(),
                        2,
                        "scale={scale} tilted={tilted} inset={inset}"
                    );
                    let lens = |p: Point3| {
                        (p - frame.origin()).dot(frame.x()) > x && cylinder.signed_distance(p) < 0.
                    };
                    let locations: Vec<_> = groups
                        .iter()
                        .map(|g| lens(g.sample.expect("interior witness").0))
                        .collect();
                    assert_ne!(
                        locations[0], locations[1],
                        "scale={scale} tilted={tilted} inset={inset}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod seam_region_tests {
    use super::super::arrange::{Piece, Sources};
    use super::*;
    use openkernel_geom::Circle;
    use openkernel_math::Frame;
    use std::sync::Arc;

    #[test]
    fn canceling_seam_uses_remain_in_their_spherical_region() {
        for scale in [0.01, 1., 10.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -2., 4.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                let sphere: Surface = Sphere::new(frame.origin(), scale, frame.z(), frame.x())
                    .unwrap()
                    .into();
                for height in [-0.4, 0.4] {
                    let equator: Curve = Circle::new(frame.origin(), frame.z(), frame.x(), scale)
                        .unwrap()
                        .into();
                    let seam: Curve = Circle::new(
                        frame.point(0., 0., height * scale),
                        frame.z(),
                        frame.x(),
                        scale * (1. - height * height).sqrt(),
                    )
                    .unwrap()
                    .into();
                    let mut a = Arrangement {
                        vertices: vec![seam.point(-0.4), seam.point(0.5)],
                        ..Default::default()
                    };
                    a.pieces.push(Piece {
                        curve: Arc::new(equator),
                        span: (0., TAU),
                        ends: None,
                        cut: true,
                        sources: Sources::default(),
                    });
                    a.pieces.push(Piece {
                        curve: Arc::new(seam),
                        span: (-0.4, 0.5),
                        ends: Some([0, 1]),
                        cut: true,
                        sources: Sources::default(),
                    });
                    let loops = vec![
                        vec![Use {
                            piece: 0,
                            forward: true,
                        }],
                        vec![Use {
                            piece: 0,
                            forward: false,
                        }],
                        vec![
                            Use {
                                piece: 1,
                                forward: true,
                            },
                            Use {
                                piece: 1,
                                forward: false,
                            },
                        ],
                    ];
                    let groups = super::super::trace::group_loops(
                        &a,
                        &sphere,
                        Sense::Positive,
                        &loops,
                        &[],
                        1e-8 * scale,
                    )
                    .unwrap();
                    assert_eq!(groups.len(), 2);
                    let held = groups.iter().find(|g| g.loops.contains(&2)).unwrap();
                    let p = held.sample.expect("region witness").0;
                    assert!(
                        (p - frame.origin()).dot(frame.z()) * height > 0.,
                        "scale={scale} tilted={tilted} height={height}"
                    );
                    assert_eq!(held.loops.len(), 2);
                }
            }
        }
    }
}
