//! Blends whose sections are not arcs of circles: conics, quarter
//! ellipses, curves that carry a face's curvature on, and Bézier curves
//! given outright.
//!
//! Every volume and area here is worked out in this file from the section
//! itself, written down as a Bézier curve in the plane across the edge and
//! integrated by Gauss's rule: the region between the curve and the corner
//! for what is cut away or filled in, the curve's length for the new face,
//! and Pappus's theorem where the edge is a circle.

use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, blend_edges_with_section, blend_edges_with_tapered_section, blend_tapered, block,
    cylinder, extrude, mass_properties, split_by_plane, tessellate, unite, BlendError,
    BlendSection, FacetOptions, ModelError, Profile, ProfileSide,
};
use openkernel_topo::{check, Body, EdgeId, FaceId, VertexId};
use std::f64::consts::PI;

type Flat = [f64; 2];

/// A Bézier curve in a plane, rational if its weights are not all one,
/// and its derivative.
fn bezier(points: &[Flat], weights: &[f64], t: f64) -> (Flat, Flat) {
    let lifted: Vec<[f64; 3]> = (points.iter().zip(weights))
        .map(|(p, w)| [p[0] * w, p[1] * w, *w])
        .collect();
    let at = |mut net: Vec<[f64; 3]>| {
        while net.len() > 1 {
            net = (net.windows(2))
                .map(|pair| [0, 1, 2].map(|k| pair[0][k] * (1.0 - t) + pair[1][k] * t))
                .collect();
        }
        net[0]
    };
    let degree = (points.len() - 1) as f64;
    let steps = (lifted.windows(2))
        .map(|pair| [0, 1, 2].map(|k| (pair[1][k] - pair[0][k]) * degree))
        .collect();
    let (h, d) = (at(lifted), at(steps));
    (
        [h[0] / h[2], h[1] / h[2]],
        [
            (d[0] * h[2] - h[0] * d[2]) / (h[2] * h[2]),
            (d[1] * h[2] - h[1] * d[2]) / (h[2] * h[2]),
        ],
    )
}

/// The integral of a smooth function over nought to one: Gauss's rule
/// with eight points on each of 64 pieces.
fn integral(f: impl Fn(f64) -> f64) -> f64 {
    const NODES: [(f64, f64); 4] = [
        (0.183_434_642_495_649_8, 0.362_683_783_378_362),
        (0.525_532_409_916_329, 0.313_706_645_877_887_3),
        (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
        (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
    ];
    let pieces = 64;
    let half = 0.5 / pieces as f64;
    (0..pieces)
        .map(|i| {
            let middle = (2 * i + 1) as f64 * half;
            (NODES.iter())
                .map(|(x, w)| w * (f(middle - half * x) + f(middle + half * x)))
                .sum::<f64>()
                * half
        })
        .sum()
}

/// A section in the plane across an edge: the corner, the steps from it to
/// the section's ends on the two faces, and the curve between them in the
/// frame of those three.
struct Across {
    corner: Flat,
    steps: [Flat; 2],
    points: Vec<Flat>,
    weights: Vec<f64>,
}

impl Across {
    fn at(&self, t: f64) -> (Flat, Flat) {
        let (p, d) = bezier(&self.points, &self.weights, t);
        let [a, b] = self.steps;
        (
            [
                self.corner[0] + p[0] * a[0] + p[1] * b[0],
                self.corner[1] + p[0] * a[1] + p[1] * b[1],
            ],
            [d[0] * a[0] + d[1] * b[0], d[0] * a[1] + d[1] * b[1]],
        )
    }

    /// Twice the area swept by the line from the corner to the curve, for
    /// each unit of the parameter.
    fn sweep(&self, t: f64) -> f64 {
        let (p, d) = self.at(t);
        let from = [p[0] - self.corner[0], p[1] - self.corner[1]];
        (from[0] * d[1] - from[1] * d[0]).abs()
    }

    /// The area between the curve and the corner.
    fn area(&self) -> f64 {
        integral(|t| 0.5 * self.sweep(t))
    }

    fn length(&self) -> f64 {
        integral(|t| {
            let (_, d) = self.at(t);
            d[0].hypot(d[1])
        })
    }

    /// The integral of the first coordinate over the region between the
    /// curve and the corner: the volume it sweeps for each radian turned
    /// about the second axis. On the line from the corner to a point of
    /// the curve the coordinate is a third of the way from the corner's to
    /// the point's on average, weighted by the area.
    fn turned(&self) -> f64 {
        integral(|t| {
            let (p, _) = self.at(t);
            self.sweep(t) * (self.corner[0] / 6.0 + p[0] / 3.0)
        })
    }

    /// The area of the cone the curve sweeps, for each unit that the
    /// integral of its size along the edge comes to, when it grows by
    /// `rate` of its size for each unit along the edge: the curve c and
    /// the edge's direction e give the face E(s) + r(s) c(t), whose
    /// element of area is r √(|c′|² + r′² (c × c′ · e)²).
    fn slanted(&self, rate: f64) -> f64 {
        integral(|t| {
            let (_, d) = self.at(t);
            (d[0] * d[0] + d[1] * d[1] + (rate * self.sweep(t)).powi(2)).sqrt()
        })
    }

    /// The area the curve sweeps for each radian turned about the second
    /// axis.
    fn band(&self) -> f64 {
        integral(|t| {
            let (p, d) = self.at(t);
            p[0] * d[0].hypot(d[1])
        })
    }
}

/// The sections tried, each with its curve in the frame of the corner,
/// between flat faces at the inside angle given.
fn sections(angle: f64) -> Vec<(&'static str, BlendSection, Vec<Flat>, Vec<f64>)> {
    let conic = |rho: f64| {
        (
            vec![[1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
            vec![1.0, rho / (1.0 - rho), 1.0],
        )
    };
    let mut all = Vec::new();
    for (name, rho) in [("parabola", 0.5), ("flat conic", 0.3), ("sharp conic", 0.8)] {
        let (points, weights) = conic(rho);
        all.push((name, BlendSection::Conic { rho }, points, weights));
    }
    // An arc that turns through the angle the faces lack of a straight
    // line has the cosine of half of that for its middle weight.
    let weight = (0.5 * (PI - angle)).cos();
    all.push((
        "ellipse",
        BlendSection::Elliptic,
        conic(0.0).0,
        vec![1.0, weight, 1.0],
    ));
    all.push((
        "curvature",
        BlendSection::Curvature,
        vec![[1.0, 0.0], [0.5, 0.0], [0.0, 0.0], [0.0, 0.5], [0.0, 1.0]],
        vec![1.0; 5],
    ));
    let cubic = vec![[1.0, 0.0], [0.4, 0.0], [0.0, 0.25], [0.0, 1.0]];
    all.push((
        "cubic",
        BlendSection::Bezier {
            points: cubic.clone(),
            weights: None,
        },
        cubic.clone(),
        vec![1.0; 4],
    ));
    let weights = vec![1.0, 2.0, 0.5, 1.0];
    all.push((
        "rational cubic",
        BlendSection::Bezier {
            points: cubic.clone(),
            weights: Some(weights.clone()),
        },
        cubic,
        weights,
    ));
    all
}

fn sound(name: &str, body: &Body, faces: usize, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    assert_eq!(body.faces().count(), faces, "{name}: faces");
    let mass = mass_properties(body).unwrap();
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs();
    assert!(
        close(mass.volume, volume),
        "{name}: volume {} not {volume}",
        mass.volume
    );
    assert!(
        close(mass.area, area),
        "{name}: area {} not {area}",
        mass.area
    );
    assert!(
        tessellate(body, &FacetOptions::default())
            .unwrap()
            .is_closed(),
        "{name}"
    );
}

fn sizes(body: &Body) -> (f64, f64) {
    let mass = mass_properties(body).unwrap();
    (mass.volume, mass.area)
}

/// The flat face of a body through a point whose normal runs along a
/// direction, either way.
fn flat_face(body: &Body, through: Point3, square: Vec3) -> FaceId {
    let found: Vec<FaceId> = (body.faces())
        .filter(
            |&f| match body.surface(body.face(f).surface.unwrap()).def.as_basic() {
                Some(Surface::Plane(plane)) => {
                    plane.normal.cross(square).norm() < 1e-12
                        && (through - plane.point).dot(plane.normal).abs() < 1e-9
                }
                _ => false,
            },
        )
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

/// The edge of a body between two points.
fn edge_between(body: &Body, a: Point3, b: Point3) -> EdgeId {
    let found: Vec<EdgeId> = (body.edges())
        .filter(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                let [p, q] = ends.map(|v| body.position(v));
                (p.distance(a) < 1e-9 && q.distance(b) < 1e-9)
                    || (p.distance(b) < 1e-9 && q.distance(a) < 1e-9)
            })
        })
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

/// The vertex of a body at a point.
fn vertex_at(body: &Body, at: Point3) -> VertexId {
    let found: Vec<VertexId> = (body.vertices())
        .filter(|&v| body.position(v).distance(at) < 1e-9)
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

/// The whole circle of a body about the z axis at a height and radius.
fn ring(body: &Body, height: f64, radius: f64) -> EdgeId {
    let found: Vec<EdgeId> = (body.edges())
        .filter(|&e| match body.edge_curve(e) {
            Some((Curve::Circle(circle), _)) => {
                (circle.centre.z - height).abs() < 1e-9
                    && (circle.radius - radius).abs() < 1e-9
                    && circle.centre.x.hypot(circle.centre.y) < 1e-9
            }
            _ => false,
        })
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

const TALL: f64 = 12.0;
const SIDE: f64 = 10.0;

/// A prism 12 tall on the rhombus of side 10 with one corner at the origin,
/// one side along x and the inside angle given there.
fn rhombus(angle: f64) -> Body {
    let (a, b) = (
        Vec3::X * SIDE,
        Vec3::new(angle.cos(), angle.sin(), 0.0) * SIDE,
    );
    let o = Point3::new(0.0, 0.0, 0.0);
    let outline = Profile::polygon(Vec3::Z, &[o, o + a, o + a + b, o + b]).unwrap();
    extrude(&outline, Vec3::Z * TALL).unwrap()
}

/// An upright edge of a prism is cut away between two faces at 90, 60 and
/// 120 degrees, equally and unequally far from the edge, whichever face is
/// named first.
#[test]
fn a_straight_edge_between_flat_faces() {
    for degrees in [90.0f64, 60.0, 120.0] {
        let angle = degrees.to_radians();
        let body = rhombus(angle);
        let (whole, skin) = sizes(&body);
        assert!((whole - SIDE * SIDE * angle.sin() * TALL).abs() < 1e-9);
        let o = Point3::new(0.0, 0.0, 0.0);
        let edge = edge_between(&body, o, o + Vec3::Z * TALL);
        let along = [Vec3::X, Vec3::new(angle.cos(), angle.sin(), 0.0)];
        let walls = along.map(|way| flat_face(&body, o, Vec3::Z.cross(way)));
        for (name, section, points, weights) in sections(angle) {
            for (first, d) in [(0, [3.0, 3.0]), (0, [1.0, 3.0]), (1, [1.0, 3.0])] {
                let name = format!("{degrees} {name} {first} {d:?}");
                // The section runs from the face named, d[0] across it, to
                // the other, d[1] across that.
                let across = Across {
                    corner: [0.0, 0.0],
                    steps: [(first, d[0]), (1 - first, d[1])]
                        .map(|(k, reach)| [along[k].x * reach, along[k].y * reach]),
                    points: points.clone(),
                    weights: weights.clone(),
                };
                let round =
                    blend_edges_with_section(&body, &[(edge, walls[first])], d[0], d[1], &section)
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                let (cut, length) = (across.area(), across.length());
                sound(
                    &name,
                    &round,
                    7,
                    whole - cut * TALL,
                    skin - (d[0] + d[1]) * TALL - 2.0 * cut + length * TALL,
                );
            }
        }
    }
}

/// The corner of a section is known in closed form for three of them
/// between faces at a right angle: a third of the triangle for a parabola,
/// the square less a quarter of the ellipse, and a tenth of the rectangle
/// for the quartic.
#[test]
fn the_quadrature_agrees_with_the_closed_forms() {
    let across = |k: usize| {
        let (_, _, points, weights) = sections(0.5 * PI).swap_remove(k);
        Across {
            corner: [0.0, 0.0],
            steps: [[2.0, 0.0], [0.0, 3.0]],
            points,
            weights,
        }
    };
    assert!((across(0).area() - 2.0 * 3.0 / 6.0).abs() < 1e-14);
    assert!((across(3).area() - 2.0 * 3.0 * (1.0 - PI / 4.0)).abs() < 1e-14);
    assert!((across(4).area() - 2.0 * 3.0 / 10.0).abs() < 1e-14);
}

/// The inside corner of an L is filled in.
#[test]
fn a_concave_edge_is_filled() {
    let at = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let outline = [
        at(0.0, 0.0),
        at(20.0, 0.0),
        at(20.0, 10.0),
        at(10.0, 10.0),
        at(10.0, 20.0),
        at(0.0, 20.0),
    ];
    let body = extrude(
        &Profile::polygon(Vec3::Z, &outline).unwrap(),
        Vec3::Z * TALL,
    )
    .unwrap();
    let (whole, skin) = sizes(&body);
    let foot = at(10.0, 10.0);
    let edge = edge_between(&body, foot, foot + Vec3::Z * TALL);
    let wall = flat_face(&body, foot, Vec3::Y);
    for (name, section, points, weights) in sections(0.5 * PI) {
        for d in [[3.0, 3.0], [4.0, 1.5]] {
            let across = Across {
                corner: [10.0, 10.0],
                steps: [[d[0], 0.0], [0.0, d[1]]],
                points: points.clone(),
                weights: weights.clone(),
            };
            let round = blend_edges_with_section(&body, &[(edge, wall)], d[0], d[1], &section)
                .unwrap_or_else(|e| panic!("{name} {d:?}: {e}"));
            let (fill, length) = (across.area(), across.length());
            sound(
                &format!("{name} {d:?}"),
                &round,
                9,
                whole + fill * TALL,
                skin - (d[0] + d[1]) * TALL + 2.0 * fill + length * TALL,
            );
        }
    }
}

/// The top rim of a cylinder, and the foot of a boss on a plate: the
/// section is turned about the axis.
#[test]
fn a_circular_edge_turns_the_section() {
    let (radius, height) = (5.0, 10.0);
    let can = cylinder(&Frame::world(), radius, height).unwrap();
    let (whole, skin) = sizes(&can);
    let rim = ring(&can, height, radius);
    let top = flat_face(&can, Point3::new(0.0, 0.0, height), Vec3::Z);
    for (name, section, points, weights) in sections(0.5 * PI) {
        for d in [[2.0, 2.0], [1.0, 3.0], [3.0, 0.5]] {
            // In across the top, and down the side.
            let across = Across {
                corner: [radius, height],
                steps: [[-d[0], 0.0], [0.0, -d[1]]],
                points: points.clone(),
                weights: weights.clone(),
            };
            let round = blend_edges_with_section(&can, &[(rim, top)], d[0], d[1], &section)
                .unwrap_or_else(|e| panic!("rim {name} {d:?}: {e}"));
            let inner = radius - d[0];
            sound(
                &format!("rim {name} {d:?}"),
                &round,
                4,
                whole - 2.0 * PI * across.turned(),
                skin - PI * (radius * radius - inner * inner) - 2.0 * PI * radius * d[1]
                    + 2.0 * PI * across.band(),
            );
        }
    }

    let (thick, wide) = (5.0, 30.0);
    let plate = block(&Frame::world(), wide, wide, thick).unwrap();
    let boss = unite(&plate, &cylinder(&Frame::world(), radius, height).unwrap()).unwrap();
    let (whole, skin) = sizes(&boss);
    let foot = ring(&boss, thick, radius);
    let floor = flat_face(&boss, Point3::new(0.0, 0.0, thick), Vec3::Z);
    for (name, section, points, weights) in sections(0.5 * PI) {
        for d in [[2.0, 2.0], [3.0, 1.0]] {
            // Out across the plate, and up the boss.
            let across = Across {
                corner: [radius, thick],
                steps: [[d[0], 0.0], [0.0, d[1]]],
                points: points.clone(),
                weights: weights.clone(),
            };
            let round = blend_edges_with_section(&boss, &[(foot, floor)], d[0], d[1], &section)
                .unwrap_or_else(|e| panic!("foot {name} {d:?}: {e}"));
            let outer = radius + d[0];
            sound(
                &format!("foot {name} {d:?}"),
                &round,
                9,
                whole + 2.0 * PI * across.turned(),
                skin - PI * (outer * outer - radius * radius) - 2.0 * PI * radius * d[1]
                    + 2.0 * PI * across.band(),
            );
        }
    }
}

/// A quarter of a disc, rounded along its arc: the blend runs out through
/// the two flat sides.
#[test]
fn an_arc_runs_out_through_flat_ends() {
    let (radius, height) = (6.0, 4.0);
    let o = Point3::new(0.0, 0.0, 0.0);
    let (a, b) = (o + Vec3::X * radius, o + Vec3::Y * radius);
    let outline = Profile::new(
        o,
        Vec3::Z,
        &[
            ProfileSide::Line { to: a },
            ProfileSide::Arc {
                to: b,
                centre: o,
                anticlockwise: true,
            },
            ProfileSide::Line { to: o },
        ],
    )
    .unwrap();
    let body = extrude(&outline, Vec3::Z * height).unwrap();
    let (whole, skin) = sizes(&body);
    let up = Vec3::Z * height;
    let edge = edge_between(&body, a + up, b + up);
    let top = flat_face(&body, o + up, Vec3::Z);
    for (name, section, points, weights) in sections(0.5 * PI) {
        for d in [[1.5, 1.5], [1.0, 2.5]] {
            let across = Across {
                corner: [radius, height],
                steps: [[-d[0], 0.0], [0.0, -d[1]]],
                points: points.clone(),
                weights: weights.clone(),
            };
            let round = blend_edges_with_section(&body, &[(edge, top)], d[0], d[1], &section)
                .unwrap_or_else(|e| panic!("{name} {d:?}: {e}"));
            let inner = radius - d[0];
            let quarter = 0.5 * PI;
            sound(
                &format!("{name} {d:?}"),
                &round,
                6,
                whole - quarter * across.turned(),
                skin - 0.5 * quarter * (radius * radius - inner * inner)
                    - quarter * radius * d[1]
                    - 2.0 * across.area()
                    + quarter * across.band(),
            );
        }
    }
}

/// A straight edge between a flat face and a cylinder along it: the flat
/// side of a half cylinder. The section's corner is where the flat face
/// and the cylinder's tangent at the section's end cross, which is off
/// the edge, and what is cut away lies between the section, the flat face
/// and the cylinder itself.
#[test]
fn a_straight_edge_beside_a_cylinder() {
    let (radius, height) = (5.0, 12.0);
    let (low, high) = (
        Point3::new(0.0, -radius, 0.0),
        Point3::new(0.0, radius, 0.0),
    );
    let outline = Profile::new(
        low,
        Vec3::Z,
        &[
            ProfileSide::Arc {
                to: high,
                centre: Point3::new(0.0, 0.0, 0.0),
                anticlockwise: true,
            },
            ProfileSide::Line { to: low },
        ],
    )
    .unwrap();
    let body = extrude(&outline, Vec3::Z * height).unwrap();
    let (whole, skin) = sizes(&body);
    let edge = edge_between(&body, high, high + Vec3::Z * height);
    let flat = flat_face(&body, high, Vec3::X);
    let (mut kept, mut refused) = (0, 0);
    for (name, section, points, weights) in sections(0.5 * PI) {
        for d in [[1.5, 1.5], [1.0, 3.0], [2.5, 0.75]] {
            let name = format!("{name} {d:?}");
            let made = blend_edges_with_section(&body, &[(edge, flat)], d[0], d[1], &section);
            // The distance on the cylinder is a chord. Its end is the angle
            // of that chord round from the edge, and the tangent there
            // meets the flat face above the edge.
            let turn = 2.0 * (0.5 * d[1] / radius).asin();
            let on_flat = [0.0, radius - d[0]];
            let on_round = [radius * turn.sin(), radius * turn.cos()];
            let corner = [0.0, radius / turn.cos()];
            // The section that keeps the faces' curvature has its middle
            // control point off the cylinder's tangent by 4/3 of the
            // cylinder's curvature times the square of half the way back
            // along that tangent to the corner, and on the flat face,
            // which is at the cosine of the angle to the tangent's normal.
            let points = if matches!(section, BlendSection::Curvature) {
                let back = [corner[1] - on_flat[1], radius * turn.tan()];
                let off = 4.0 / 3.0 * (0.5 * back[1]).powi(2) / radius;
                let mut points = points.clone();
                points[2] = [off / turn.cos() / back[0], 0.0];
                points
            } else {
                points.clone()
            };
            // The weight of an arc that turns from the flat face to that
            // tangent, a quarter turn and the angle more.
            let weights = if matches!(section, BlendSection::Elliptic) {
                vec![1.0, (0.5 * (0.5 * PI + turn)).cos(), 1.0]
            } else {
                weights.clone()
            };
            let across = Across {
                corner,
                steps: [on_flat, on_round].map(|p| [p[0] - corner[0], p[1] - corner[1]]),
                points,
                weights,
            };
            // A section flatter where it leaves the cylinder than the
            // cylinder is there comes out through it before it turns back
            // in, and is no blend.
            let leaves = (1..1000).any(|i| {
                let (p, _) = across.at(i as f64 / 1000.0);
                p[0].hypot(p[1]) > radius + 1e-12
            });
            if leaves {
                assert!(
                    matches!(made, Err(BlendError::Tool(ModelError::BadProfile(_)))),
                    "{name}: {:?}",
                    made.map(|_| ())
                );
                refused += 1;
                continue;
            }
            let round = made.unwrap_or_else(|e| panic!("{name}: {e}"));
            kept += 1;
            // Round the outline of what is cut away, anticlockwise: down
            // the flat face, which sweeps nothing about the axis, along
            // the section, and back round the cylinder.
            let cut = integral(|t| {
                let (p, d) = across.at(t);
                0.5 * (p[0] * d[1] - p[1] * d[0])
            }) + 0.5 * radius * radius * turn;
            sound(
                &name,
                &round,
                5,
                whole - cut * height,
                skin - (d[0] + radius * turn) * height - 2.0 * cut + across.length() * height,
            );
        }
    }
    assert!(kept > 0 && refused > 0, "{kept} {refused}");
}

/// Three blends that meet at a corner of a block cut each other. What
/// they take together is the three less what any two share, and more by
/// what all three share, which is less than what two do.
///
/// Two of them that share a face both touch it where their ends on it
/// cross, so the curve they meet in ends at a point where they touch each
/// other, at the edge of each one's face. Two are made. With the third the
/// curve is followed past the edge of a face, where it ends at no point of
/// that surface, and until it ends where the faces touch the corner is
/// refused: what is held here is that it is never made wrong.
#[test]
fn blends_that_meet_at_a_corner_cut_each_other_or_are_refused() {
    let side = 10.0;
    let cube = block(&Frame::world(), side, side, side).unwrap();
    let (whole, _) = sizes(&cube);
    let corner = Point3::new(5.0, 5.0, side);
    let ways = [-Vec3::X, -Vec3::Y, -Vec3::Z];
    let edges: Vec<(EdgeId, FaceId)> = (0..3)
        .map(|k| {
            let edge = edge_between(&cube, corner, corner + ways[k] * side);
            // Each edge with one of its faces: the one square to the next way.
            (edge, flat_face(&cube, corner, ways[(k + 1) % 3]))
        })
        .collect();
    let d = 2.0;
    // A parabola's corner is a third of the triangle. At a depth z below
    // one face it is d(1 − √(z/d))² wide, and two of the blends share the
    // square of that: d³/15 in all.
    let (one, two) = (d * d / 6.0 * side, d * d * d / 15.0);
    for count in [2, 3] {
        let section = BlendSection::Conic { rho: 0.5 };
        let made = blend_edges_with_section(&cube, &edges[..count], d, d, &section);
        let round = match made {
            Ok(round) => round,
            Err(_) if count == 3 => continue,
            Err(error) => panic!("two blends that share a face: {error}"),
        };
        assert_eq!(check(&round), []);
        assert!(tessellate(&round, &FacetOptions::default())
            .unwrap()
            .is_closed());
        let taken = whole - sizes(&round).0;
        if count == 2 {
            assert!((taken - (2.0 * one - two)).abs() < 1e-9, "{taken}");
        } else {
            assert!(
                taken > 3.0 * one - 3.0 * two && taken < 3.0 * one - 2.0 * two,
                "{taken}"
            );
        }
    }
    // One alone takes exactly its share.
    let alone =
        blend_edges_with_section(&cube, &edges[..1], d, d, &BlendSection::Conic { rho: 0.5 })
            .unwrap();
    assert!((whole - sizes(&alone).0 - one).abs() < 1e-9);
}

#[test]
fn sections_that_are_not_sound_and_corners_not_made_are_refused() {
    let cube = block(&Frame::world(), 10.0, 10.0, 10.0).unwrap();
    let corner = Point3::new(5.0, 5.0, 10.0);
    let edge = edge_between(&cube, corner, corner - Vec3::X * 10.0);
    let top = flat_face(&cube, corner, Vec3::Z);
    let side = flat_face(&cube, Point3::new(-5.0, -5.0, 0.0), Vec3::X);
    let with = |section: BlendSection, d: f64| {
        blend_edges_with_section(&cube, &[(edge, top)], d, 1.0, &section).err()
    };
    for rho in [0.0, 1.0, 1.5, f64::NAN] {
        assert!(matches!(
            with(BlendSection::Conic { rho }, 1.0),
            Some(BlendError::Tool(_))
        ));
    }
    let outside = BlendSection::Bezier {
        points: vec![[1.0, 0.0], [0.7, 0.7], [0.0, 1.0]],
        weights: None,
    };
    assert!(matches!(with(outside, 1.0), Some(BlendError::Tool(_))));
    assert_eq!(
        with(BlendSection::Elliptic, 0.0),
        Some(BlendError::BadRadius)
    );
    assert_eq!(
        with(BlendSection::Elliptic, f64::INFINITY),
        Some(BlendError::BadRadius)
    );
    // A face that is not at the edge.
    assert!(matches!(
        blend_edges_with_section(&cube, &[(edge, side)], 1.0, 1.0, &BlendSection::Elliptic),
        Err(BlendError::Unsupported(e, _)) if e == edge
    ));

    // The foot of a square boss: two of its edges turn a corner whose
    // third edge, the boss's upright one, bends the other way.
    let plate = block(&Frame::world(), 30.0, 30.0, 5.0).unwrap();
    let boss = unite(&plate, &block(&Frame::world(), 10.0, 10.0, 12.0).unwrap()).unwrap();
    let foot = Point3::new(5.0, 5.0, 5.0);
    let floor = flat_face(&boss, foot, Vec3::Z);
    let pair =
        [-Vec3::X, -Vec3::Y].map(|way| (edge_between(&boss, foot, foot + way * 10.0), floor));
    assert!(matches!(
        blend_edges_with_section(&boss, &pair, 1.0, 1.0, &BlendSection::Elliptic),
        Err(BlendError::Unsupported(..))
    ));
    // One of them alone ends in the plane of the boss's next wall.
    let one = blend_edges_with_section(&boss, &pair[..1], 1.0, 1.0, &BlendSection::Elliptic);
    if let Ok(one) = one {
        assert_eq!(check(&one), []);
        let fill = (1.0 - PI / 4.0) * 10.0;
        assert!((sizes(&one).0 - sizes(&boss).0 - fill).abs() < 1e-9);
    }
}

/// The bodies of four brep-bench cases, held to the volumes and areas the
/// bench gives for them, which the formulas of this file give as well.
#[test]
fn the_bench_sections() {
    // conic-edge and g2-edge: a block 20 by 10 by 10, the edge where its
    // top meets its end x = 20, three across each.
    let slab = block(&Frame::at(Point3::new(10.0, 5.0, 0.0)), 20.0, 10.0, 10.0).unwrap();
    let corner = Point3::new(20.0, 0.0, 10.0);
    let edge = edge_between(&slab, corner, corner + Vec3::Y * 10.0);
    let top = flat_face(&slab, corner, Vec3::Z);
    for (section, volume, area) in [
        (BlendSection::Conic { rho: 0.5 }, 1985.0, 985.696757204207),
        (BlendSection::Curvature, 1991.0, 989.5431943968352),
    ] {
        let round = blend_edges_with_section(&slab, &[(edge, top)], 3.0, 3.0, &section).unwrap();
        sound("bench edge", &round, 7, volume, area);
    }
    // parabolic-cylinder-rim and elliptic-section-cylinder-rim: the top
    // rim of a cylinder of radius 5 and height 10.
    let can = cylinder(&Frame::world(), 5.0, 10.0).unwrap();
    let rim = ring(&can, 10.0, 5.0);
    let top = flat_face(&can, Point3::new(0.0, 0.0, 10.0), Vec3::Z);
    for (section, d, volume, area) in [
        (
            BlendSection::Conic { rho: 0.5 },
            [2.0, 2.0],
            766.129728455431,
            446.19935825865923,
        ),
        (
            BlendSection::Elliptic,
            [1.0, 3.0],
            766.0759734642396,
            448.13774725142827,
        ),
    ] {
        let round = blend_edges_with_section(&can, &[(rim, top)], d[0], d[1], &section).unwrap();
        sound("bench rim", &round, 4, volume, area);
    }
    // polynomial-round-with-zero-end-curvature: a block 10 by 8 by 6 and
    // the upright edge at (10, 0), with the curve of degree seven
    // (3X(t), 3Y(t)), X = t − 9t⁵/5 + 2t⁶ − 4t⁷/7 and Y = 2t³ − t⁴, from
    // 3X(1) = 66/35 along the face y = 0 to 3 along the face x = 10. Its
    // control points are those of 1 − X/X(1) and of Y.
    let slab = block(&Frame::at(Point3::new(5.0, 4.0, 0.0)), 10.0, 8.0, 6.0).unwrap();
    let foot = Point3::new(10.0, 0.0, 0.0);
    let edge = edge_between(&slab, foot, foot + Vec3::Z * 6.0);
    let front = flat_face(&slab, foot, Vec3::Y);
    let first = [17.0, 12.0, 7.0, 2.0].map(|n| n / 22.0);
    let second = [2.0 / 35.0, 1.0 / 5.0, 3.0 / 7.0, 5.0 / 7.0];
    let points = vec![
        [1.0, 0.0],
        [first[0], 0.0],
        [first[1], 0.0],
        [first[2], second[0]],
        [first[3], second[1]],
        [0.0, second[2]],
        [0.0, second[3]],
        [0.0, 1.0],
    ];
    let section = BlendSection::Bezier {
        points,
        weights: None,
    };
    let round =
        blend_edges_with_section(&slab, &[(edge, front)], 66.0 / 35.0, 3.0, &section).unwrap();
    sound(
        "bench polynomial",
        &round,
        7,
        475.6636363636364,
        369.925974025974,
    );
}

/// Every kind of section, growing and shrinking along the upright edge of
/// a prism and coming to a point at its top. The section a height z up
/// the edge is the first one made 1 + (ratio − 1) z / 12 times as large,
/// so what is cut away is the first section's corner times the integral
/// of the square of that, the faces lose a trapezium each, the ends lose
/// the corner at its two sizes, and the new face is part of a cone.
#[test]
fn a_section_that_grows_along_its_edge() {
    let mut refused = Vec::new();
    for degrees in [90.0f64, 60.0, 120.0] {
        let angle = degrees.to_radians();
        let body = rhombus(angle);
        let (whole, skin) = sizes(&body);
        let o = Point3::new(0.0, 0.0, 0.0);
        let edge = edge_between(&body, o, o + Vec3::Z * TALL);
        let along = [Vec3::X, Vec3::new(angle.cos(), angle.sin(), 0.0)];
        let wall = flat_face(&body, o, Vec3::Z.cross(along[0]));
        for (name, section, points, weights) in sections(angle) {
            for (d, ratio, foot) in [
                ([1.5, 1.5], 2.0, 0.0),
                ([3.0, 1.0], 0.5, 0.0),
                ([1.0, 2.0], 3.0, TALL),
                ([2.0, 3.0], 0.0, 0.0),
                ([2.0, 3.0], 0.0, TALL),
            ] {
                let name = format!("{degrees} {name} {d:?} {ratio} from {foot}");
                let across = Across {
                    corner: [0.0, 0.0],
                    steps: [0, 1].map(|k| [along[k].x * d[k], along[k].y * d[k]]),
                    points: points.clone(),
                    weights: weights.clone(),
                };
                let from = vertex_at(&body, o + Vec3::Z * foot);
                let round = match blend_edges_with_tapered_section(
                    &body,
                    &[(edge, wall, from)],
                    d[0],
                    d[1],
                    ratio,
                    &section,
                ) {
                    Ok(round) => round,
                    Err(e) if ratio == 0.0 => {
                        refused.push(format!("{name}: {e}"));
                        continue;
                    }
                    Err(e) => panic!("{name}: {e}"),
                };
                let corner = across.area();
                // The integrals of the size and of its square up the edge.
                let (size, square) = (
                    0.5 * TALL * (1.0 + ratio),
                    TALL * (1.0 + ratio + ratio * ratio) / 3.0,
                );
                sound(
                    &name,
                    &round,
                    7,
                    whole - corner * square,
                    skin - (d[0] + d[1]) * size - corner * (1.0 + ratio * ratio)
                        + size * across.slanted((ratio - 1.0) / TALL),
                );
            }
        }
    }
    // Between walls that are not square some sections that come to a
    // point are not made yet. Beside the apex of the cone the nearest
    // point of the spline is found on the wrong side of it, the body that
    // comes of that is seen to be faulty, and it is not handed back.
    let fault = "a blend could not be applied: the result has 1 faults and was not returned";
    let known = [
        "60 sharp conic [2.0, 3.0] 0 from 0",
        "60 sharp conic [2.0, 3.0] 0 from 12",
        "120 ellipse [2.0, 3.0] 0 from 0",
        "120 curvature [2.0, 3.0] 0 from 0",
        "120 cubic [2.0, 3.0] 0 from 0",
    ];
    assert_eq!(refused, known.map(|name| format!("{name}: {fault}")));
}

/// The integral over the angle a round turns through, from −half to half,
/// of √(1 + rate² (1 − cos θ / cos half)²): the area of a round of
/// circular sections for each unit that the integral of its radius along
/// the edge comes to, when the radius grows at `rate`.
fn cone_of_circles(half: f64, rate: f64) -> f64 {
    integral(|t| {
        let theta = half * (2.0 * t - 1.0);
        (1.0 + (rate * (1.0 - theta.cos() / half.cos())).powi(2)).sqrt()
    }) * 2.0
        * half
}

/// The radii of a round at an edge's two ends, in the order the body
/// holds them, given the radius at the end that is at `low`.
fn radii(body: &Body, edge: EdgeId, low: Point3, at_low: f64, at_high: f64) -> [f64; 2] {
    let [first, _] = body.edge_ends(edge).unwrap();
    if body.position(first).distance(low) < 1e-9 {
        [at_low, at_high]
    } else {
        [at_high, at_low]
    }
}

/// Rounds whose sections square to the edge are arcs of circles, of a
/// radius that changes evenly along it: four bodies of brep-bench, held
/// to the closed forms worked out here and to the bench's numbers.
#[test]
fn a_round_whose_radius_changes_evenly() {
    let quarter = 1.0 - PI / 4.0;
    // A cube's edge, the radius from one to two.
    let cube = block(&Frame::at(Point3::new(5.0, 5.0, 0.0)), 10.0, 10.0, 10.0).unwrap();
    let foot = Point3::new(10.0, 10.0, 0.0);
    let edge = edge_between(&cube, foot, foot + Vec3::Z * 10.0);
    let round = blend_tapered(&cube, edge, radii(&cube, edge, foot, 1.0, 2.0)).unwrap();
    let volume = 1000.0 - 70.0 / 3.0 * quarter;
    let area = 570.0 - 5.0 * quarter + 15.0 * cone_of_circles(PI / 4.0, 0.1);
    assert!((volume - 994.9926238126071).abs() < 1e-10 && (area - 592.4995517137655).abs() < 1e-10);
    sound("cube", &round, 7, volume, area);

    // The same edge, the radius from two to nothing at the top, where the
    // round comes to a point at the cube's corner.
    let round = blend_tapered(&cube, edge, radii(&cube, edge, foot, 2.0, 0.0)).unwrap();
    let volume = 1000.0 - 40.0 / 3.0 * quarter;
    let area = 580.0 - 4.0 * quarter + 10.0 * cone_of_circles(PI / 4.0, 0.2);
    assert!((volume - 997.1386421786326).abs() < 1e-10 && (area - 594.8778376869467).abs() < 1e-10);
    sound("to a point", &round, 7, volume, area);
    assert_eq!(round.vertices().count(), 9);

    // The inside edge of an L, the radius from one to three: filled in.
    let at = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let outline = [
        at(0.0, 0.0),
        at(20.0, 0.0),
        at(20.0, 4.0),
        at(6.0, 4.0),
        at(6.0, 12.0),
        at(0.0, 12.0),
    ];
    let ell = extrude(
        &Profile::polygon(Vec3::Z, &outline).unwrap(),
        Vec3::Z * 10.0,
    )
    .unwrap();
    let foot = at(6.0, 4.0);
    let edge = edge_between(&ell, foot, foot + Vec3::Z * 10.0);
    let round = blend_tapered(&ell, edge, radii(&ell, edge, foot, 1.0, 3.0)).unwrap();
    let volume = 1280.0 + 130.0 / 3.0 * quarter;
    let area = 856.0 + 10.0 * quarter + 20.0 * cone_of_circles(PI / 4.0, 0.2);
    assert!((volume - 1289.299412919444).abs() < 1e-10 && (area - 889.6185084327392).abs() < 1e-10);
    sound("inside edge", &round, 9, volume, area);

    // An edge of a hexagonal prism, where the sides meet at 120 degrees,
    // the radius from one to four.
    let corners: Vec<Point3> = (0..6)
        .map(|k| {
            let turn = f64::from(k) * PI / 3.0;
            at(6.0 * turn.cos(), 6.0 * turn.sin())
        })
        .collect();
    let prism = extrude(
        &Profile::polygon(Vec3::Z, &corners).unwrap(),
        Vec3::Z * 10.0,
    )
    .unwrap();
    let foot = at(6.0, 0.0);
    let edge = edge_between(&prism, foot, foot + Vec3::Z * 10.0);
    let round = blend_tapered(&prism, edge, radii(&prism, edge, foot, 1.0, 4.0)).unwrap();
    let corner = 1.0 / 3f64.sqrt() - PI / 6.0;
    let volume = 540.0 * 3f64.sqrt() - 70.0 * corner;
    let area = 108.0 * 3f64.sqrt() + 360.0 - 50.0 / 3f64.sqrt() - 17.0 * corner
        + 25.0 * cone_of_circles(PI / 6.0, 0.3);
    assert!((volume - 931.5448315358009).abs() < 1e-10 && (area - 543.4750692845354).abs() < 1e-10);
    sound("hexagon", &round, 9, volume, area);
}

/// Part of a circular edge rounded with a radius that grows with the
/// angle round its axis: brep-bench's half cylinder, of radius 5 and
/// height 6, its curved rim rounded from 1 where it leaves the flat side
/// to 2 where it comes back to it. Every section through the axis is a
/// quarter circle of the radius r there, which takes (1 − π/4)r² at a
/// distance from the axis that Pappus's centroid gives. The round's own
/// face is S(φ, θ) = ((5 − r + r cos θ) e(φ), 6 − r + r sin θ), whose
/// area is the integral of r √((5 − r + r cos θ)² + r′²(1 − sin θ − cos θ)²).
/// The face is fitted, so the sizes are held to what a fit within a tenth
/// of the resolution leaves and not to rounding.
#[test]
fn a_round_of_an_arc_whose_radius_changes_with_the_angle() {
    let (radius, height) = (5.0, 6.0);
    let (low, high) = (
        Point3::new(0.0, -radius, 0.0),
        Point3::new(0.0, radius, 0.0),
    );
    let outline = Profile::new(
        low,
        Vec3::Z,
        &[
            ProfileSide::Arc {
                to: high,
                centre: Point3::new(0.0, 0.0, 0.0),
                anticlockwise: true,
            },
            ProfileSide::Line { to: low },
        ],
    )
    .unwrap();
    let body = extrude(&outline, Vec3::Z * height).unwrap();
    let up = Vec3::Z * height;
    let rim = |body: &Body| {
        (body.edges())
            .find(|&e| {
                matches!(body.edge_curve(e), Some((Curve::Circle(_), _)))
                    && body.edge_ends(e).is_some_and(|ends| {
                        ends.iter()
                            .all(|&v| (body.position(v).z - height).abs() < 1e-9)
                    })
            })
            .unwrap()
    };
    let edge = rim(&body);
    let quarter = 1.0 - PI / 4.0;
    let moment = 5.0 / 6.0 - PI / 4.0;
    for (first, last) in [(1.0, 2.0), (2.0, 1.0), (0.5, 2.5)] {
        let name = format!("{first} {last}");
        let round = blend_tapered(&body, edge, radii(&body, edge, low + up, first, last))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(check(&round), [], "{name}");
        assert_eq!(round.faces().count(), 5, "{name}");
        // Over the half turn, by the fraction t of it.
        let r = |t: f64| first + (last - first) * t;
        let slope = (last - first) / PI;
        let over = |f: &dyn Fn(f64) -> f64| PI * integral(|t| f(r(t)));
        let volume = 0.5 * PI * radius * radius * height
            - over(&|r| radius * quarter * r * r - moment * r * r * r);
        let face = PI
            * integral(|t| {
                let r = r(t);
                0.5 * PI
                    * integral(|s| {
                        let (sin, cos) = (0.5 * PI * s).sin_cos();
                        let out = radius - r + r * cos;
                        r * (out * out + (slope * (1.0 - sin - cos)).powi(2)).sqrt()
                    })
            });
        let area = 2.0 * radius * height - quarter * (first * first + last * last)
            + over(&|r| 0.5 * (radius - r).powi(2))
            + over(&|r| radius * (height - r))
            + 0.5 * PI * radius * radius
            + face;
        if (first, last) == (1.0, 2.0) {
            // The bench's own numbers.
            assert!((volume - 228.31860381364436).abs() < 1e-12, "{volume}");
            assert!((area - 221.09030860032684).abs() < 1e-12, "{area}");
        }
        let (made, skin) = sizes(&round);
        assert!(
            (made - volume).abs() < 1e-7 * volume,
            "{name}: volume {made} not {volume}"
        );
        assert!(
            (skin - area).abs() < 1e-7 * area,
            "{name}: area {skin} not {area}"
        );
        assert!(
            tessellate(&round, &FacetOptions::default())
                .unwrap()
                .is_closed(),
            "{name}"
        );
    }
    // A round that comes to a point there is not made.
    assert!(matches!(
        blend_tapered(&body, edge, radii(&body, edge, low + up, 0.0, 2.0)),
        Err(BlendError::Unsupported(..))
    ));
}

/// A round that grows along an edge and runs out through a slanted end,
/// and one that fills an inside edge up to a leaning end, are what is
/// left of the round of a longer body when the body is cut off aslant.
#[test]
fn a_tapered_round_at_a_slanted_end() {
    let at = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let ell = [
        at(0.0, 0.0),
        at(20.0, 0.0),
        at(20.0, 4.0),
        at(6.0, 4.0),
        at(6.0, 12.0),
        at(0.0, 12.0),
    ];
    let square = [at(0.0, 0.0), at(10.0, 0.0), at(10.0, 10.0), at(0.0, 10.0)];
    for (name, outline, foot, faces) in [
        ("out through", &square[..], at(10.0, 10.0), 7),
        ("up to", &ell[..], at(6.0, 4.0), 9),
    ] {
        for lean in [
            Vec3::new(0.3, 0.2, 1.0),
            Vec3::new(-0.25, 0.35, 1.0),
            Vec3::new(-0.3, -0.3, 1.0),
        ] {
            for (low, high) in [(1.0, 3.0), (2.5, 0.5)] {
                let name = format!("{name} {lean:?} {low} {high}");
                let tall =
                    extrude(&Profile::polygon(Vec3::Z, outline).unwrap(), Vec3::Z * 20.0).unwrap();
                let middle = foot + Vec3::Z * 10.0;
                let cut = |body: &Body| split_by_plane(body, middle, lean).unwrap().below.unwrap();
                // Rounded all the way up, then cut off.
                let edge = edge_between(&tall, foot, foot + Vec3::Z * 20.0);
                let whole = blend_tapered(&tall, edge, radii(&tall, edge, foot, low, high))
                    .unwrap_or_else(|e| panic!("{name}: whole: {e}"));
                let (volume, area) = sizes(&cut(&whole));
                // Cut off, then rounded as far as the cut.
                let short = cut(&tall);
                let edge = edge_between(&short, foot, middle);
                let half = 0.5 * (low + high);
                let round = blend_tapered(&short, edge, radii(&short, edge, foot, low, half))
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                sound(&name, &round, faces, volume, area);
            }
        }
    }
}

#[test]
fn tapers_that_cannot_be_made_are_refused() {
    let cube = block(&Frame::world(), 10.0, 10.0, 10.0).unwrap();
    let corner = Point3::new(5.0, 5.0, 10.0);
    let edge = edge_between(&cube, corner, corner - Vec3::X * 10.0);
    let top = flat_face(&cube, corner, Vec3::Z);
    let (near, far) = (
        vertex_at(&cube, corner),
        vertex_at(&cube, Point3::new(-5.0, -5.0, 0.0)),
    );
    let tapered = |vertex: VertexId, ratio: f64| {
        let section = BlendSection::Elliptic;
        blend_edges_with_tapered_section(&cube, &[(edge, top, vertex)], 1.0, 1.0, ratio, &section)
    };
    for ratio in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(tapered(near, ratio).err(), Some(BlendError::BadRadius));
    }
    assert!(matches!(
        tapered(far, 2.0),
        Err(BlendError::Unsupported(e, _)) if e == edge
    ));
    // A ratio of one is the blend of one section all along.
    let even = blend_edges_with_section(&cube, &[(edge, top)], 1.0, 1.0, &BlendSection::Elliptic);
    assert_eq!(sizes(&tapered(near, 1.0).unwrap()), sizes(&even.unwrap()));
    for bad in [[0.0, 0.0], [-1.0, 1.0], [1.0, f64::NAN]] {
        assert_eq!(
            blend_tapered(&cube, edge, bad).err(),
            Some(BlendError::BadRadius)
        );
    }
    // Equal radii are an ordinary round.
    let (volume, area) = sizes(&blend_tapered(&cube, edge, [1.0, 1.0]).unwrap());
    let (plain, plain_area) = sizes(&blend_edges(&cube, &[edge], 1.0).unwrap());
    assert!((volume - plain).abs() < 1e-9 && (area - plain_area).abs() < 1e-9);
    // An edge that is not straight, and one beside a cylinder.
    let can = cylinder(&Frame::world(), 5.0, 10.0).unwrap();
    let rim = ring(&can, 10.0, 5.0);
    assert!(matches!(
        blend_tapered(&can, rim, [1.0, 2.0]),
        Err(BlendError::Unsupported(e, _)) if e == rim
    ));
    // Two that turn a corner whose third edge bends the other way.
    let plate = block(&Frame::world(), 30.0, 30.0, 5.0).unwrap();
    let boss = unite(&plate, &block(&Frame::world(), 10.0, 10.0, 12.0).unwrap()).unwrap();
    let foot = Point3::new(5.0, 5.0, 5.0);
    let floor = flat_face(&boss, foot, Vec3::Z);
    let from = vertex_at(&boss, foot);
    let pair =
        [-Vec3::X, -Vec3::Y].map(|way| (edge_between(&boss, foot, foot + way * 10.0), floor, from));
    assert!(matches!(
        blend_edges_with_tapered_section(&boss, &pair, 1.0, 1.0, 2.0, &BlendSection::Elliptic),
        Err(BlendError::Unsupported(..))
    ));
}
