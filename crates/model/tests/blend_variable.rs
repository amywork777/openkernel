use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, blend_variable, block, extrude, mass_properties, tessellate, BlendError, Profile,
};
use openkernel_topo::{check, Body, EdgeId};

fn vertical(body: &Body, x: f64, y: f64) -> EdgeId {
    body.edges()
        .find(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                ends.iter().all(|&v| {
                    let p = body.position(v);
                    (p.x - x).abs() < 1e-10 && (p.y - y).abs() < 1e-10
                })
            })
        })
        .unwrap()
}

// A right triangle less an elliptical segment, integrated over height.
// The endpoints of the arc lie one radius from the corner on each wall.
fn removed([a, b]: [f64; 2], height: f64) -> f64 {
    let k2 = ((b - a) / height).powi(2);
    let angle = k2.acos();
    let scale = (1. + k2).sqrt() / (1. - k2).powf(1.5);
    let area = (1. - scale * (angle - angle.sin())) / 2.;
    height * area * (a * a + a * b + b * b) / 3.
}

#[test]
fn rolling_radius_increases_or_decreases_along_a_block() {
    let body = block(&Frame::world(), 4., 6., 5.).unwrap();
    let edge = vertical(&body, 2., 3.);
    for radii in [[0.2, 1.2], [1.2, 0.2], [0.5, 0.75]] {
        let rounded = blend_variable(&body, edge, radii).unwrap();
        assert_eq!(check(&rounded), []);
        assert!(tessellate(&rounded, &Default::default())
            .unwrap()
            .is_closed());
        let volume = mass_properties(&rounded).unwrap().volume;
        assert!(
            (120. - volume - removed(radii, 5.)).abs() < 1e-8,
            "{volume}"
        );
        let cone = rounded
            .faces()
            .find_map(
                |f| match rounded.surface(rounded.face(f).surface?).def.as_basic()? {
                    Surface::Cone(c) => Some(c),
                    _ => None,
                },
            )
            .unwrap();
        let [p, q] = body.edge_ends(edge).unwrap().map(|v| body.position(v));
        let surface = Surface::Cone(*cone);
        for i in 0..=20 {
            let t = i as f64 / 20.;
            let r = radii[0] + (radii[1] - radii[0]) * t;
            let centre = p.lerp(q, t) - (Vec3::X + Vec3::Y) * r;
            for n in [Vec3::X, Vec3::Y] {
                let contact = centre + n * r;
                assert!(surface.signed_distance(contact).abs() < 1e-10);
                assert!(surface.normal_near(contact).unwrap().distance(n) < 1e-10);
            }
        }
        assert_eq!(
            rounded
                .edges()
                .filter(|&e| matches!(rounded.edge_curve(e), Some((Curve::Ellipse(_), _))))
                .count(),
            2
        );
    }
}

#[test]
fn concave_radius_fills_a_reentrant_corner() {
    let points = [(0., 0.), (5., 0.), (5., 2.), (2., 2.), (2., 5.), (0., 5.)]
        .map(|(x, y)| Vec3::new(x, y, 0.));
    let angle = extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 4.).unwrap();
    let edge = vertical(&angle, 2., 2.);
    let radii = [0.3, 0.9];
    let rounded = blend_variable(&angle, edge, radii).unwrap();
    assert_eq!(check(&rounded), []);
    assert!((mass_properties(&rounded).unwrap().volume - 64. - removed(radii, 4.)).abs() < 1e-8);
    assert!(tessellate(&rounded, &Default::default())
        .unwrap()
        .is_closed());
}

#[test]
fn constant_limit_and_invalid_laws() {
    let body = block(&Frame::world(), 4., 6., 2.).unwrap();
    let edge = vertical(&body, 2., 3.);
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(
            blend_variable(&body, edge, [0.1, bad]).unwrap_err(),
            BlendError::BadRadius
        );
    }
    assert!(blend_variable(&body, edge, [0.1, 2.2]).is_err());
    let a = blend_variable(&body, edge, [0.4; 2]).unwrap();
    let b = blend_edges(&body, &[edge], 0.4).unwrap();
    openkernel_topo::compare(&a, &b).unwrap();
}

#[test]
fn shallow_and_steep_rates_on_short_edges() {
    let b = block(&Frame::world(), 6., 8., 2.).unwrap();
    let edge = vertical(&b, 3., 4.);
    for r in [
        [0.5, 0.500000001],
        [0.5, 0.5001],
        [0.35, 2.15],
        [2.15, 0.35],
    ] {
        let rounded = blend_variable(&b, edge, r).unwrap_or_else(|e| panic!("{r:?}: {e:?}"));
        assert_eq!(check(&rounded), []);
        let volume = mass_properties(&rounded).unwrap().volume;
        assert!(
            (volume + removed(r, 2.) - 96.).abs() < 1e-8,
            "{r:?} {volume}"
        );
    }
}

#[test]
fn acute_and_obtuse_wedges_share_the_wall_contact_law() {
    for angle in [
        std::f64::consts::FRAC_PI_3,
        2. * std::f64::consts::FRAC_PI_3,
    ] {
        let (s, c) = angle.sin_cos();
        let a = Vec3::X;
        let b = Vec3::new(c, s, 0.);
        let profile = Profile::polygon(Vec3::Z, &[Vec3::ZERO, a * 6., b * 6.]).unwrap();
        let wedge = extrude(&profile, Vec3::Z * 3.).unwrap();
        let edge = vertical(&wedge, 0., 0.);
        let [p, q] = wedge.edge_ends(edge).unwrap().map(|v| wedge.position(v));
        let rounded = blend_variable(&wedge, edge, [0.2, 0.8]).unwrap();
        assert_eq!(check(&rounded), []);
        let surface = rounded
            .faces()
            .find_map(|f| {
                let surface = rounded.surface(rounded.face(f).surface?).def.as_basic()?;
                matches!(surface, Surface::Cone(_)).then_some(surface)
            })
            .unwrap();
        for i in 0..=16 {
            let t = i as f64 / 16.;
            let reach = (0.2 + 0.6 * t) / (angle * 0.5).tan();
            for (wall, normal) in [(a, -Vec3::Y), (b, Vec3::Z.cross(b))] {
                let contact = p.lerp(q, t) + wall * reach;
                assert!(surface.signed_distance(contact).abs() < 1e-10);
                assert!(surface.normal_near(contact).unwrap().distance(normal) < 1e-10);
            }
        }
        assert!(tessellate(&rounded, &Default::default())
            .unwrap()
            .is_closed());
    }
}

fn test_arc(b: &Body, height: f64) {
    let edge = b.edges().find(|&e| {
        matches!(b.edge_curve(e), Some((Curve::Circle(c),_)) if (c.centre.z-height).abs()<1e-9)
    }).unwrap();
    for radii in [[0.2, 0.6], [0.6, 0.2]] {
        let rounded = blend_variable(b, edge, radii).unwrap();
        assert_eq!(check(&rounded), []);
        assert!(tessellate(&rounded, &Default::default())
            .unwrap()
            .is_closed());
        let patch = rounded
            .faces()
            .find_map(
                |f| match rounded.surface(rounded.face(f).surface?).def.as_basic()? {
                    Surface::Nurbs(s) => Some(s),
                    _ => None,
                },
            )
            .unwrap();
        for i in 0..=20 {
            let u = i as f64 / 20.;
            let mut top = patch.point(u, 0.);
            let mut side = patch.point(u, 1.);
            if top.z < side.z {
                std::mem::swap(&mut top, &mut side);
            }
            assert!((top.z - height).abs() < 1e-8);
            assert!((side.x.hypot(side.y) - 3.).abs() < 1e-8);
            for v in [0., 1.] {
                let p = patch.point(u, v);
                let n = patch.normal(u, v).unwrap();
                let radial = Vec3::new(p.x, p.y, 0.).normalized().unwrap();
                let wall = if p.z > height - 1e-6 { Vec3::Z } else { radial };
                assert!(n.cross(wall).norm() < 1e-6, "{n:?} {wall:?}");
            }
        }
        let (curve, _) = b.edge_curve(edge).unwrap();
        let span = b.edge_interval(edge).unwrap();
        // Check both signed directions in the original edge parameter.
        for t in [0.2, 0.5, 0.8] {
            let p = curve.point(span.at(t));
            let radial = Vec3::new(p.x, p.y, 0.).normalized().unwrap();
            let r = radii[0] + (radii[1] - radii[0]) * t;
            for contact in [p - Vec3::Z * r, p - radial * r] {
                let (u, v) = patch.parameters_of(contact);
                assert!(patch.point(u, v).distance(contact) < 1e-7);
            }
        }
        assert!(blend_variable(b, edge, [0.1, 3.1]).is_err());
        let m = mass_properties(&rounded).unwrap();
        assert!(m.volume < mass_properties(b).unwrap().volume);
    }
}

#[test]
fn varying_radius_on_a_quarter_circle() {
    use openkernel_model::revolve_through;
    let profile = Profile::polygon(
        -Vec3::Y,
        &[
            Vec3::ZERO,
            Vec3::X * 3.,
            Vec3::new(3., 0., 2.),
            Vec3::Z * 2.,
        ],
    )
    .unwrap();
    let b = revolve_through(&profile, Vec3::ZERO, Vec3::Z, std::f64::consts::FRAC_PI_2).unwrap();
    test_arc(&b, 2.);
}

#[test]
fn varying_radius_on_a_d_bar() {
    use openkernel_model::{cylinder, subtract};
    let rod = cylinder(&Frame::world(), 3., 2.).unwrap();
    let knife = block(&Frame::at(Vec3::new(4., 0., -1.)), 6., 10., 4.).unwrap();
    test_arc(&subtract(&rod, &knife).unwrap(), 2.);
}

#[test]
fn variable_radius_fills_a_concave_circular_step() {
    let p = [(0., 0.), (4., 0.), (4., 1.), (2., 1.), (2., 3.), (0., 3.)]
        .map(|(x, z)| Vec3::new(x, 0., z));
    let profile = Profile::polygon(-Vec3::Y, &p).unwrap();
    let b = openkernel_model::revolve_through(&profile, Vec3::ZERO, Vec3::Z, 2.).unwrap();
    let edge=b.edges().find(|&e| {
        matches!(b.edge_curve(e),Some((Curve::Circle(c),_)) if c.centre.z==1. && c.radius==2.)
    }).unwrap();
    let filled = blend_variable(&b, edge, [0.2, 0.5]).unwrap();
    assert_eq!(check(&filled), []);
    assert!(mass_properties(&filled).unwrap().volume > mass_properties(&b).unwrap().volume);
    assert!(tessellate(&filled, &Default::default())
        .unwrap()
        .is_closed());
}

#[test]
fn oblique_stops_cut_the_cone_at_the_wall_contacts() {
    let profile = Profile::polygon(
        -Vec3::Y,
        &[
            Vec3::ZERO,
            Vec3::new(4., 0., -0.8),
            Vec3::new(4., 0., 6.),
            Vec3::Z * 4.,
        ],
    )
    .unwrap();
    let b = extrude(&profile, -Vec3::Y * 4.).unwrap();
    let edge = vertical(&b, 0., 0.);
    for radii in [[0.2, 0.9], [0.9, 0.2]] {
        let out = blend_variable(&b, edge, radii).unwrap();
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
        let [p, q] = b.edge_ends(edge).unwrap().map(|v| b.position(v));
        let rate = (radii[1] - radii[0]) / (q.z - p.z);
        for (z, r) in [(p.z, radii[0]), (q.z, radii[1])] {
            let slope = if z == 0. { -0.2 } else { 0.5 };
            let x = r / (1. - slope * rate);
            for contact in [Vec3::new(x, 0., z + slope * x), Vec3::new(0., -r, z)] {
                assert!(
                    out.vertices()
                        .any(|v| out.position(v).distance(contact) < 1e-8),
                    "{contact:?}"
                );
            }
        }
        assert_eq!(
            out.edges()
                .filter(|&e| matches!(out.edge_curve(e), Some((Curve::Ellipse(_), _))))
                .count(),
            2
        );
    }
}

#[test]
fn varying_radius_along_both_rims_of_a_conical_sector() {
    let points = [(0., 0.), (3., 0.), (2., 2.), (0., 2.)].map(|(x, z)| Vec3::new(x, 0., z));
    let profile = Profile::polygon(-Vec3::Y, &points).unwrap();
    let b = openkernel_model::revolve_through(&profile, Vec3::ZERO, Vec3::Z, 4.).unwrap();
    let mut rims = 0;
    for e in b.edges() {
        let Some((Curve::Circle(c), _)) = b.edge_curve(e) else {
            continue;
        };
        rims += 1;
        let out = blend_variable(&b, e, [0.15, 0.45]).unwrap();
        assert_eq!(check(&out), []);
        let surface = out
            .faces()
            .find_map(
                |f| match out.surface(out.face(f).surface?).def.as_basic()? {
                    Surface::Nurbs(p) => Some(p),
                    _ => None,
                },
            )
            .unwrap();
        for i in 0..=12 {
            let u = i as f64 / 12.;
            for v in [0., 1.] {
                let p = surface.point(u, v);
                let n = surface.normal(u, v).unwrap();
                if (p.z - c.centre.z).abs() < 1e-8 {
                    assert!(n.cross(Vec3::Z).norm() < 1e-6);
                } else {
                    let radial = Vec3::new(p.x, p.y, 0.);
                    assert!((radial.norm() + 0.5 * p.z - 3.).abs() < 1e-8);
                    assert!(n.cross(radial.normalized().unwrap() + Vec3::Z * 0.5).norm() < 1e-6);
                }
            }
        }
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
    }
    assert_eq!(rims, 2);
}

#[test]
fn oblique_cylinder_rim_uses_the_length_of_the_ellipse() {
    use openkernel_model::{cylinder, intersect};
    let blank = cylinder(&Frame::world(), 3., 6.).unwrap();
    let quadrant = block(&Frame::at(Vec3::new(2., 2., -1.)), 4., 4., 8.).unwrap();
    let axis = Vec3::new(0.4, 0.1, 1.).normalized().unwrap();
    let height = Vec3::Z * 4.;
    let below = block(
        &Frame::from_z(height - axis * 10., axis).unwrap(),
        20.,
        20.,
        10.,
    )
    .unwrap();
    let sector = intersect(&intersect(&blank, &quadrant).unwrap(), &below).unwrap();
    let edge = sector
        .edges()
        .find(|&e| matches!(sector.edge_curve(e), Some((Curve::Ellipse(_), _))))
        .unwrap();
    for radii in [[0.16, 0.42], [0.42, 0.16], [0.25, 0.25]] {
        let out = blend_variable(&sector, edge, radii).unwrap();
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
        assert!(mass_properties(&out).unwrap().volume < mass_properties(&sector).unwrap().volume);
        let patch = out
            .faces()
            .find_map(
                |f| match out.surface(out.face(f).surface?).def.as_basic()? {
                    Surface::Nurbs(s) => Some(s),
                    _ => None,
                },
            )
            .unwrap();
        let start = sector.position(sector.edge_ends(edge).unwrap()[0]);
        let length = |t: f64| {
            let mut last = start;
            let mut sum = 0.;
            for j in 1..=1024 {
                let (sin, cos) = (t * j as f64 / 1024.).sin_cos();
                let p = if start.x > start.y {
                    Vec3::new(3. * cos, 3. * sin, 0.)
                } else {
                    Vec3::new(3. * sin, 3. * cos, 0.)
                };
                let p = p + Vec3::Z * ((height - p).dot(axis) / axis.z);
                sum += p.distance(last);
                last = p;
            }
            sum
        };
        for i in 0..=12 {
            let u = i as f64 / 12.;
            for v in [0., 1.] {
                let p = patch.point(u, v);
                let n = patch.normal(u, v).unwrap();
                let radial = Vec3::new(p.x, p.y, 0.);
                if (p - height).dot(axis).abs() < 1e-8 {
                    assert!(n.cross(axis).norm() < 1e-5);
                } else {
                    assert!((radial.norm() - 3.).abs() < 1e-8);
                    assert!(n.cross(radial).norm() < 1e-5);
                    let t = if start.x > start.y {
                        p.y.atan2(p.x)
                    } else {
                        p.x.atan2(p.y)
                    };
                    let expected = radii[0]
                        + (radii[1] - radii[0]) * length(t) / length(std::f64::consts::FRAC_PI_2);
                    let r = (height - p).dot(axis) / (1. - axis.dot(radial / 3.));
                    assert!((r - expected).abs() < 1e-7, "{r} {expected}");
                }
            }
        }
    }
}

fn spatial_rail() -> (Body, EdgeId) {
    spatial_rail_dimensions(6., 4., 2., 1.)
}

fn spatial_rail_dimensions(w: f64, d: f64, h: f64, bend: f64) -> (Body, EdgeId) {
    spatial_rail_variant(w, d, h, bend, false, false)
}

fn spatial_rail_variant(
    w: f64,
    d: f64,
    h: f64,
    bend: f64,
    cubic: bool,
    rational: bool,
) -> (Body, EdgeId) {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
    use openkernel_topo::Sense;
    let mut b = block(&Frame::world(), w, d, h).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let front = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(-Vec3::Y))
        .unwrap();
    let e = b
        .edges()
        .find(|&e| [top, front].iter().all(|f| b.faces_of_edge(e).contains(f)))
        .unwrap();
    let u = NurbsDirection {
        degree: if cubic { 3 } else { 5 },
        knots: if cubic {
            KnotVector::from_distinct(&[0., 0.2, 0.5, 0.8, 1.], &[4, 1, 1, 1, 4]).unwrap()
        } else {
            KnotVector::from_distinct(&[0., 0.4, 1.], &[6, 1, 6]).unwrap()
        },
        count: 7,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    for face in [top, front] {
        let mut points = vec![];
        for i in 0..7 {
            let x = (i as f64 / 6. - 0.5) * w;
            let p = Vec3::new(
                x,
                -d / 2. + bend * d * [0., 0., 0.2, 0.0625, -0.15, 0., 0.][i],
                h + bend * h * [0., 0., 0.225, 0.3, 0.375, 0., 0.][i],
            );
            if face == top {
                points.extend([p, Vec3::new(x, d / 2., h)]);
            } else {
                points.extend([Vec3::new(x, -d / 2., 0.), p]);
            }
        }
        let weights = rational.then(|| {
            (0..7)
                .flat_map(|i| [[0.4, 1.8, 0.7, 2.2, 0.6, 1.3, 0.8][i]; 2])
                .collect()
        });
        let net = NurbsSurface::new(u.clone(), v.clone(), points, weights).unwrap();
        if face == top {
            let rail = net.iso_curve(true, 0.).unwrap();
            let sense = if b.position(b.edge_ends(e).unwrap()[0]).x < 0. {
                Sense::Positive
            } else {
                Sense::Negative
            };
            let id = b.add_curve(Curve::Nurbs(rail), sense);
            b.set_edge_curve(e, Some(id));
        }
        let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
        b.set_face_surface(face, Some(id), Sense::Positive);
    }
    assert_eq!(check(&b), []);
    (b, e)
}

#[test]
fn variable_radius_on_a_spatial_spline() {
    let (body, e) = spatial_rail();
    let (curve, _) = body.edge_curve(e).unwrap();
    let span = body.edge_interval(e).unwrap();
    let mut lengths = vec![0.];
    for i in 0..4096 {
        let p = |k| curve.point(span.at(k as f64 / 4096.));
        lengths.push(lengths[i] + p(i).distance(p(i + 1)));
    }
    for radii in [[0.15, 0.32], [0.28, 0.14], [0.2; 2]] {
        let out = blend_variable(&body, e, radii).unwrap();
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
        if radii[0] == radii[1] {
            let constant = blend_edges(&body, &[e], radii[0]).unwrap();
            openkernel_topo::compare(&out, &constant).unwrap();
        }
        let mut centres = [Vec3::ZERO; 17];
        let mut rails = 0;
        for edge in out.edges() {
            let Some((Curve::Nurbs(c), _)) = out.edge_curve(edge) else {
                continue;
            };
            let faces = out.faces_of_edge(edge);
            if !faces.iter().all(|&f| {
                matches!(
                    out.surface(out.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Nurbs(_))
                )
            }) {
                continue;
            }
            rails += 1;
            for i in 0..=16 {
                let p = c.point(i as f64 / 16.);
                let normal = |f| {
                    let s = out
                        .surface(out.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) < body.res_linear());
                    s.normal(u, v).unwrap() * out.face_orientation(f).unwrap().sign()
                };
                let r = radii[0] + (radii[1] - radii[0]) * lengths[i * 256] / lengths[4096];
                let centre = p - normal(faces[0]) * r;
                if rails == 1 {
                    centres[i] = centre;
                } else {
                    assert!(centres[i].distance(centre) < 1e-6);
                }
                let gap = normal(faces[0]).distance(normal(faces[1]));
                assert!(gap < 1e-5, "{gap}");
            }
        }
        assert_eq!(rails, 2);
    }
    assert!(blend_variable(&body, e, [0.1, 3.]).is_err());
}

#[test]
fn one_radius_law_across_subdivided_spline_edges() {
    use openkernel_model::blend_variable_chain;
    use openkernel_topo::Sense;
    let (body, e) = spatial_rail();
    let span = body.edge_interval(e).unwrap();
    let (curve, _) = body.edge_curve(e).unwrap();
    let mut split = body.clone();
    let (_, Some(f)) = split.split_edge(e, curve.point(span.at(0.3))) else {
        panic!()
    };
    let (_, Some(g)) = split.split_edge(f, curve.point(span.at(0.72))) else {
        panic!()
    };
    split.reverse_edge(f);
    let radii = [0.14, 0.19];
    let expected = blend_variable(&body, e, radii).unwrap();
    let volume = mass_properties(&expected).unwrap().volume;
    for independent in [false, true] {
        if independent {
            let (Curve::Nurbs(n), way) = split.edge_curve(f).unwrap() else {
                panic!()
            };
            let id = split.add_curve(
                Curve::Nurbs(n.reversed()),
                if way.is_positive() {
                    Sense::Negative
                } else {
                    Sense::Positive
                },
            );
            split.set_edge_curve(f, Some(id));
        }
        let out = blend_variable_chain(&split, &[e, f, g], radii).unwrap();
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
        assert!((mass_properties(&out).unwrap().volume - volume).abs() < 1e-7);
        assert_eq!(out.vertices().count(), expected.vertices().count());
    }
    let uniform = blend_edges(&split, &[g, e, f], 0.15).unwrap();
    assert_eq!(check(&uniform), []);
    assert!(blend_variable_chain(&split, &[e, g], radii).is_err());
    assert!(blend_variable_chain(&split, &[e, f, e], radii).is_err());
}

#[test]
fn a_cylinder_trims_the_end_of_a_variable_round() {
    use openkernel_model::{cylinder, intersect};
    let blank = block(&Frame::world(), 4., 4., 7.).unwrap();
    let drum = cylinder(
        &Frame::from_z(Vec3::new(-4., 0., 0.), Vec3::X).unwrap(),
        5.,
        8.,
    )
    .unwrap();
    let b = intersect(&blank, &drum).unwrap();
    let e = vertical(&b, 2., 2.);
    for r in [[0.25, 0.5], [0.5, 0.25], [0.32; 2]] {
        let out = blend_variable(&b, e, r).unwrap();
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
        let c = out
            .edges()
            .find_map(|e| {
                let (Curve::Nurbs(c), _) = out.edge_curve(e)? else {
                    return None;
                };
                out.faces_of_edge(e)
                    .iter()
                    .any(|&f| {
                        matches!(
                            out.surface(out.face(f).surface.unwrap()).def.as_basic(),
                            Some(Surface::Cylinder(_))
                        )
                    })
                    .then_some(c)
            })
            .unwrap();
        for i in 0..=32 {
            let p = c.point(i as f64 / 32.);
            assert!((p.y.hypot(p.z) - 5.).abs() < b.res_linear());
        }
    }
}

#[test]
fn spatial_spline_meets_a_bowed_spline_stop() {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
    use openkernel_topo::Sense;
    let (mut body, edge) = spatial_rail();
    let cap = body
        .faces()
        .find(|&f| body.face_normal(f, 0., 0.) == Some(Vec3::X))
        .unwrap();
    let dir = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let mut points = vec![];
    for y in [-2., 0., 2.] {
        for z in [0., 1., 2.] {
            let x = if y == 0. && z == 1. { 2.6 } else { 3. };
            points.push(Vec3::new(x, y, z));
        }
    }
    let net = NurbsSurface::new(dir.clone(), dir, points, None).unwrap();
    let id = body.add_surface(Surface::Nurbs(net.clone()), Sense::Positive);
    body.set_face_surface(cap, Some(id), Sense::Positive);
    assert_eq!(check(&body), []);
    let out = blend_variable(&body, edge, [0.14, 0.21]).unwrap();
    assert_eq!(check(&out), []);
    assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
    let section = out
        .edges()
        .find_map(|e| {
            let (Curve::Nurbs(c), _) = out.edge_curve(e)? else {
                return None;
            };
            out.faces_of_edge(e).contains(&cap).then_some(c)
        })
        .unwrap();
    assert!(section.point(0.5).x < 3. - 1e-5);
    for i in 0..=32 {
        let p = section.point(i as f64 / 32.);
        let (u, v) = net.parameters_of(p);
        assert!(net.point(u, v).distance(p) < body.res_linear());
    }
}

#[test]
fn a_chain_crosses_independent_spline_walls() {
    use openkernel_geom::{KnotVector, Line, NurbsCurve, NurbsDirection, NurbsSurface};
    use openkernel_model::blend_variable_chain;
    use openkernel_topo::Sense;
    let mut body = block(&Frame::world(), 6., 4., 2.).unwrap();
    let top = body
        .faces()
        .find(|&f| body.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let across = |y| {
        body.edges()
            .find(|&e| {
                body.edge_ends(e).unwrap().iter().all(|&v| {
                    let p = body.position(v);
                    p.y == y && p.z == 2.
                })
            })
            .unwrap()
    };
    let (a, far) = (across(-2.), across(2.));
    let points = body.edge_ends(a).unwrap().map(|v| body.position(v));
    let rail = NurbsCurve::new(
        1,
        KnotVector::bezier(1, 0., 1.).unwrap(),
        points.to_vec(),
        None,
    )
    .unwrap();
    let id = body.add_curve(Curve::Nurbs(rail), Sense::Positive);
    body.set_edge_curve(a, Some(id));
    let (join, b) = body.split_edge(a, Vec3::new(0., -2., 2.));
    let b = b.unwrap();
    let end = body.split_edge(far, Vec3::new(0., 2., 2.)).0;
    let fins = body.loop_(body.face(top).loops[0]).fins();
    let at = |v| {
        *fins
            .iter()
            .find(|&&h| body.fin_vertex(h) == Some(v))
            .unwrap()
    };
    let (seam, other) = body.make_edge_face(at(join), at(end)).unwrap();
    let id = body.add_curve(
        Curve::Line(Line::new(body.position(join), Vec3::Y).unwrap()),
        Sense::Positive,
    );
    body.set_edge_curve(seam, Some(id));
    let dir = |degree| NurbsDirection {
        degree,
        knots: KnotVector::bezier(degree, 0., 1.).unwrap(),
        count: degree + 1,
    };
    for (sharp, both, unlike, speed, bowed) in [
        (false, false, false, 1., false),
        (true, false, false, 1., false),
        (false, true, false, 1., false),
        (false, true, true, 1., false),
        (false, true, false, 2., false),
        (false, true, true, 0.5, false),
        (false, false, true, 1., false),
        (false, false, false, 1., true),
    ] {
        let mut part = body.clone();
        for face in [top, other] {
            let right = part
                .loop_(part.face(face).loops[0])
                .fins()
                .iter()
                .any(|&h| part.position(part.fin_vertex(h).unwrap()).x > 0.);
            // All edges are straight. Changing the first row breaks
            // tangency. Bow both interiors in the last case, so neither
            // patch can switch speed by simply changing its rulings.
            let mut net = vec![];
            for i in 0..=7 {
                for j in 0..=2 {
                    let lift = if right && i == if sharp { 1 } else { 4 } && j == 1 {
                        0.35
                    } else if bowed && !right && i == 3 && j == 1 {
                        0.15
                    } else {
                        0.
                    };
                    let shift = if bowed && right && j == 1 { 0.6 } else { 0. };
                    net.push(Vec3::new(
                        i as f64 * 3. / 7. - if right { 0. } else { 3. },
                        2. * j as f64 - 2. + shift,
                        2. + lift,
                    ));
                }
            }
            // Swap parameters and rescale homogeneous coordinates on
            // one patch when the opposite wall also changes face.
            let (s, sense) = if unlike && !right {
                // A bilinear wall with a nonuniform transverse break
                // adjoins the degree (7, 2) bowed patch.
                let v = NurbsDirection {
                    degree: 1,
                    knots: KnotVector::new(vec![0., 0., 0.3, 1., 1.]).unwrap(),
                    count: 3,
                };
                // Shift the intermediate pole without shifting the knot.
                // One fractional linear map cannot undo this speed change.
                let mid = if both { -0.8 } else { -1.4 };
                let points = [-3., 0.]
                    .into_iter()
                    .flat_map(|x| [-2., mid, 2.].map(|y| Vec3::new(x, y, 2.)))
                    .collect();
                (
                    NurbsSurface::new(dir(1), v, points, None).unwrap(),
                    Sense::Positive,
                )
            } else if both && right {
                let transposed = (0..24).map(|i| net[(i % 8) * 3 + i / 8]).collect();
                // Rescale the transverse Bezier parameter by a fractional
                // linear map. This preserves the entire bowed surface.
                let weights = (0..24).map(|i| 2. * f64::powi(speed, i / 8)).collect();
                (
                    NurbsSurface::new(dir(2), dir(7), transposed, Some(weights)).unwrap(),
                    Sense::Negative,
                )
            } else {
                (
                    NurbsSurface::new(dir(7), dir(2), net, None).unwrap(),
                    Sense::Positive,
                )
            };
            let id = part.add_surface(Surface::Nurbs(s), Sense::Positive);
            part.set_face_surface(face, Some(id), sense);
        }
        if both {
            let front = part
                .faces()
                .find(|&f| part.face_normal(f, 0., 0.) == Some(-Vec3::Y))
                .unwrap();
            let base = part
                .edges()
                .find(|&e| {
                    part.edge_ends(e).unwrap().iter().all(|&v| {
                        let q = part.position(v);
                        q.y == -2. && q.z == 0.
                    })
                })
                .unwrap();
            let foot = part.split_edge(base, Vec3::new(0., -2., 0.)).0;
            let fins = part.loop_(part.face(front).loops[0]).fins();
            let at = |v| {
                *fins
                    .iter()
                    .find(|&&h| part.fin_vertex(h) == Some(v))
                    .unwrap()
            };
            let (divider, _) = part.make_edge_face(at(foot), at(join)).unwrap();
            let id = part.add_curve(
                Curve::Line(Line::new(part.position(foot), Vec3::Z).unwrap()),
                Sense::Positive,
            );
            part.set_edge_curve(divider, Some(id));
        }
        assert_eq!(check(&part), []);
        let result = blend_variable_chain(&part, &[a, b], [0.14, 0.19]);
        if sharp {
            assert!(result.is_err());
            continue;
        }
        let out = result.unwrap();
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
        assert!(out.edges().any(|e| {
            matches!(out.edge_curve(e), Some((Curve::Nurbs(c), _))
                if c.point(0.2).z.max(c.point(0.8).z) > 2.001)
        }));
        assert!(part.contains(seam));
    }
}

// The long top edge meets a quarter cylinder tangent to the flat.
// The limiting end section must turn onto the arc, away from the rail.
#[test]
fn a_round_stops_on_a_tangent_quarter_cylinder() {
    use openkernel_model::ProfileSide::{Arc, Line};
    let p = |x, y| Vec3::new(x, y, 0.);
    let profile = Profile::new(
        p(0., 0.),
        Vec3::Z,
        &[
            Line { to: p(8., 0.) },
            Arc {
                to: p(10., 2.),
                centre: p(8., 2.),
                anticlockwise: true,
            },
            Line { to: p(10., 5.) },
            Line { to: p(0., 5.) },
            Line { to: p(0., 0.) },
        ],
    )
    .unwrap();
    let b = extrude(&profile, Vec3::Z * 3.).unwrap();
    for z in [0., 3.] {
        let edge = b
            .edges()
            .find(|&e| {
                b.edge_ends(e).unwrap().iter().all(|&v| {
                    let q = b.position(v);
                    q.y.abs() < 1e-9 && (q.z - z).abs() < 1e-9
                })
            })
            .unwrap();
        for radii in [[0.2, 0.32], [0.25; 2]] {
            let out = blend_variable(&b, edge, radii).unwrap();
            assert_eq!(check(&out), []);
            assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
            let stop = out
                .edges()
                .find_map(|e| {
                    let (Curve::Nurbs(c), _) = out.edge_curve(e)? else {
                        return None;
                    };
                    out.faces_of_edge(e)
                        .iter()
                        .any(|&f| {
                            matches!(
                                out.surface(out.face(f).surface.unwrap()).def.as_basic(),
                                Some(Surface::Cylinder(_))
                            )
                        })
                        .then_some(c)
                })
                .unwrap();
            for i in 0..=32 {
                let q = stop.point(i as f64 / 32.);
                assert!(q.x >= 8. - 1e-8);
                assert!(((q.x - 8.).hypot(q.y - 2.) - 2.).abs() < b.res_linear());
            }
            assert!(stop.point(0.5).x > 8.1);
        }
    }
}

// Move a square end along (1,1,1), leaving the four sides and the
// quarter-circle section fixed. Along the diagonal the projection
// onto XY has a stationary inflection at the middle of the section.
#[test]
fn an_interior_tangent_stop_must_still_cross() {
    use openkernel_geom::{KnotVector, NurbsSurface};
    use openkernel_topo::Sense;
    let a = 1. - std::f64::consts::FRAC_1_SQRT_2;
    let k = 1. / 8f64.sqrt();
    let width = a + 3. / (1. / a - k);
    let bubble = |t: f64| t * (width - t).powi(3);
    for factor in [1., 1.1] {
        let mut body = block(
            &Frame::at(Vec3::new(width / 2., width / 2., 0.)),
            width,
            width,
            8.,
        )
        .unwrap();
        let top = body
            .faces()
            .find(|&f| body.face_normal(f, 0., 0.) == Some(Vec3::Z))
            .unwrap();
        let dir = (6, KnotVector::bezier(6, 0., width).unwrap());
        let cap = NurbsSurface::approximating(
            dir.clone(),
            dir,
            (false, false),
            (false, false),
            1e-10,
            &mut |x, y| {
                let circle = (x - 1.).powi(2) + (y - 1.).powi(2) - 1.;
                let shift = factor * k * circle * bubble(x) * bubble(y) / bubble(a).powi(2);
                Some((Vec3::new(x + shift, y + shift, 8. + shift), 1.))
            },
        )
        .unwrap();
        let id = body.add_surface(Surface::Nurbs(cap), Sense::Positive);
        body.set_face_surface(top, Some(id), Sense::Positive);
        assert_eq!(check(&body), []);
        let out = blend_variable(&body, vertical(&body, 0., 0.), [1.; 2]);
        if factor > 1. {
            assert!(out.is_err());
            continue;
        }
        assert!(body.face_normal(top, a, a).unwrap().z.abs() < 1e-10);
        let out = out.unwrap();
        assert_eq!(check(&out), []);
        let section = out
            .edges()
            .find_map(|e| {
                let (Curve::Nurbs(c), _) = out.edge_curve(e)? else {
                    return None;
                };
                out.faces_of_edge(e).contains(&top).then_some(c)
            })
            .unwrap();
        assert!(section.point(0.5).distance(Vec3::new(a, a, 8.)) < 1e-8);
        assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
    }
}

#[test]
fn trimmed_spatial_blend_mass_is_invariant_under_reflection() {
    use openkernel_math::Transform;
    use openkernel_model::copy_under;
    let (body, edge) = spatial_rail_dimensions(3., 2.4, 7.5, 0.38);
    let rounded = blend_variable(&body, edge, [0.09, 0.055]).unwrap();
    let m = mass_properties(&rounded).unwrap();
    for t in [
        Transform::reflection(Vec3::new(1., 2., 3.), Vec3::new(2., -1., 3.)).unwrap(),
        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.73).unwrap(),
    ] {
        let copy = copy_under(&rounded, &t);
        let got = mass_properties(&copy).unwrap();
        assert!(
            (got.volume / m.volume - 1.).abs() < 1e-8,
            "volume {} != {}",
            got.volume,
            m.volume
        );
        assert!(
            (got.area / m.area - 1.).abs() < 1e-8,
            "area {} != {}",
            got.area,
            m.area
        );
        assert!(got.centre.distance(t.point(m.centre)) < 1e-7);
    }
}

#[test]
fn small_spatial_blends_refine_to_preserve_wall_tangency() {
    use openkernel_math::Transform;
    use openkernel_model::copy_under;
    // One patch needs finer fitting; another already meets every check.
    // The final valid fit crosses the station cache's storage limit, which
    // must not be treated as a geometric failure.
    for [w, d, h, r, x, y, q] in [
        [
            3.3711581646151965,
            3.1055600616532195,
            12.287_663_060_238_01,
            0.4648086431001966,
            1.2891425915174477,
            1.1455542751096768,
            1.9868798498742755,
        ],
        [
            3.8445700015518574,
            1.7934945778272602,
            13.560364926524564,
            0.6644701509772002,
            -0.13668165137093158,
            -1.7594036902534296,
            2.2158965883834347,
        ],
        [
            91.98689039306345,
            50.43429214685144,
            315.4062434088005,
            8.224814001127495,
            27.477539495746367,
            45.057306824037916,
            2.764665948165914,
        ],
    ] {
        let (w, d, h, r, x, y) = (
            w * 0.001,
            d * 0.001,
            h * 0.001,
            r * 0.001,
            x * 0.001,
            y * 0.001,
        );
        let (body, edge) = spatial_rail_dimensions(w, d, h, 0.3 + q / 4.);
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
            .unwrap()
            .then(&Transform::translation(Vec3::new(x, y, h)));
        let body = copy_under(&body, &pose);
        let (rail, _) = body.edge_curve(edge).unwrap();
        let span = body.edge_interval(edge).unwrap();
        let curvature = (0..=256)
            .map(|i| {
                let d = rail.derivs(span.at(i as f64 / 256.));
                d.d1.cross(d.d2).norm() / d.d1.norm().powi(3)
            })
            .fold(0., f64::max);
        let radius = r.min(d * 0.04).min(h * 0.04).min(0.1 / curvature);
        let rounded = blend_variable(&body, edge, [radius, radius * (0.5 + q / 3.)]).unwrap();
        assert_eq!(check(&rounded), []);
        let mut rails = 0;
        for e in rounded.edges() {
            let Some((Curve::Nurbs(curve), _)) = rounded.edge_curve(e) else {
                continue;
            };
            let faces = rounded.faces_of_edge(e);
            if !faces.iter().all(|&f| {
                matches!(
                    rounded
                        .surface(rounded.face(f).surface.unwrap())
                        .def
                        .as_basic(),
                    Some(Surface::Nurbs(_))
                )
            }) {
                continue;
            }
            rails += 1;
            for i in 0..=32 {
                let point = curve.point(curve.domain().at(i as f64 / 32.));
                let normals: Vec<_> = faces
                    .iter()
                    .map(|&f| {
                        let s = rounded
                            .surface(rounded.face(f).surface.unwrap())
                            .def
                            .as_basic()
                            .unwrap();
                        let uv = s.parameters_of(point);
                        assert!(s.point(uv.0, uv.1).distance(point) < rounded.res_linear());
                        rounded.face_normal(f, uv.0, uv.1).unwrap()
                    })
                    .collect();
                assert!(normals[0].distance(normals[1]) < 2e-5);
            }
        }
        assert_eq!(rails, 2);
    }
}

#[test]
fn variable_fillets_on_cubic_rails_refine_local_curvature_changes() {
    use openkernel_math::Transform;
    use openkernel_model::{copy_under, FacetOptions};
    let (w, d, h, q) = (
        0.026678586150680186,
        0.015322924571956776,
        0.0855170562742833,
        2.0142483346373483,
    );
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            0.012917294245969234,
            0.008429398131639688,
            h,
        )));
    for rational in [false, true] {
        let (blank, edge) = spatial_rail_variant(w, d, h, 0.3 + q / 4., true, rational);
        let blank = copy_under(&blank, &pose);
        let (rail, _) = blank.edge_curve(edge).unwrap();
        let span = blank.edge_interval(edge).unwrap();
        let curvature = (0..=1024)
            .map(|i| {
                let d = rail.derivs(span.at(i as f64 / 1024.));
                d.d1.cross(d.d2).norm() / d.d1.norm().powi(3)
            })
            .fold(0., f64::max);
        let radius = (0.04 * d).min(0.04 * h).min(0.1 / curvature);
        for radii in [[radius, radius * 1.2], [radius * 1.2, radius]] {
            let rounded = blend_variable(&blank, edge, radii)
                .unwrap_or_else(|e| panic!("rational {rational} radii {radii:?}: {e:?}"));
            assert_eq!(check(&rounded), []);
            assert!(
                mass_properties(&rounded).unwrap().volume < mass_properties(&blank).unwrap().volume
            );
            assert!(tessellate(&rounded, &FacetOptions::new(w * 0.001, 0.15))
                .unwrap()
                .is_closed());
            assert_spatial_fillet_tangency(&rounded);
        }
    }
}

#[test]
fn short_extensions_of_rational_fillets_refine_their_sampling_step() {
    use openkernel_math::Transform;
    use openkernel_model::{copy_under, FacetOptions};
    let (w, d, h, q) = (
        0.2574797459057608,
        0.20823309250826728,
        0.4025847869382169,
        2.435040168311196,
    );
    let (blank, edge) = spatial_rail_variant(w, d, h, 0.3 + q / 4., true, true);
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            0.08966367526065406,
            -0.025_000_335_994_785_6,
            h,
        )));
    let blank = copy_under(&blank, &pose);
    let (rail, _) = blank.edge_curve(edge).unwrap();
    let span = blank.edge_interval(edge).unwrap();
    let curvature = (0..=256)
        .map(|i| {
            let d = rail.derivs(span.at(i as f64 / 256.));
            d.d1.cross(d.d2).norm() / d.d1.norm().powi(3)
        })
        .fold(0., f64::max);
    let radius = (0.04 * d).min(0.04 * h).min(0.1 / curvature);
    let r = [radius, radius * (0.5 + q / 3.)];
    for radii in [r, [r[1], r[0]]] {
        let rounded = blend_variable(&blank, edge, radii).unwrap();
        assert_eq!(check(&rounded), []);
        assert!(
            mass_properties(&rounded).unwrap().volume < mass_properties(&blank).unwrap().volume
        );
        assert!(tessellate(&rounded, &FacetOptions::new(w * 0.001, 0.15))
            .unwrap()
            .is_closed());
    }
}

fn assert_spatial_fillet_tangency(rounded: &Body) {
    let mut rails = 0;
    for edge in rounded.edges() {
        let Some((Curve::Nurbs(curve), _)) = rounded.edge_curve(edge) else {
            continue;
        };
        let faces = rounded.faces_of_edge(edge);
        if !faces.iter().all(|&f| {
            matches!(
                rounded
                    .surface(rounded.face(f).surface.unwrap())
                    .def
                    .as_basic(),
                Some(Surface::Nurbs(_))
            )
        }) {
            continue;
        }
        rails += 1;
        // Include the small spans introduced near curvature changes.
        let (knots, _) = curve.knots().distinct();
        for pair in knots.windows(2) {
            for fraction in [0., 0.25, 0.5, 0.75, 1.] {
                let p = curve.point(pair[0] + fraction * (pair[1] - pair[0]));
                let normals: Vec<_> = faces
                    .iter()
                    .map(|&f| {
                        let s = rounded
                            .surface(rounded.face(f).surface.unwrap())
                            .def
                            .as_basic()
                            .unwrap();
                        let (u, v) = s.parameters_of(p);
                        assert!(s.point(u, v).distance(p) < rounded.res_linear());
                        rounded.face_normal(f, u, v).unwrap()
                    })
                    .collect();
                assert!(normals[0].distance(normals[1]) < 2e-5);
            }
        }
    }
    assert_eq!(rails, 2);
}

#[test]
fn rational_fillet_station_convergence_preserves_wall_normals() {
    use openkernel_math::Transform;
    use openkernel_model::{copy_under, FacetOptions};
    let (w, d, h, q) = (
        0.005763028259840371,
        0.002878374908208216,
        0.010726054983122182,
        1.767491607498452,
    );
    let (blank, edge) = spatial_rail_variant(w, d, h, 0.3 + q / 4., true, true);
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            0.0002861451942695831,
            0.001_565_778_883_211_255,
            h,
        )));
    let blank = copy_under(&blank, &pose);
    let radius = 2.654862390548486e-5;
    let radii = [radius, radius * (0.5 + q / 3.)];
    for radii in [radii, [radii[1], radii[0]]] {
        let rounded = blend_variable(&blank, edge, radii).unwrap();
        assert_eq!(check(&rounded), []);
        assert!(
            mass_properties(&rounded).unwrap().volume < mass_properties(&blank).unwrap().volume
        );
        assert!(tessellate(&rounded, &FacetOptions::new(w * 0.001, 0.15))
            .unwrap()
            .is_closed());
        assert_spatial_fillet_tangency(&rounded);
    }
}

#[test]
fn small_tapered_fillet_stop_roots_resolve_the_fitting_scale() {
    use openkernel_math::Transform;
    use openkernel_model::copy_under;
    // A loose stop residual made the tight contact-normal refit chase noise
    // until its control-grid limit. Exercise the same shape at two scales.
    for scale in [0.001, 0.01] {
        let (w, d, h, q) = (
            3.7963241840403965 * scale,
            3.685981442756374 * scale,
            10.107640095115674 * scale,
            2.0774736346037828,
        );
        let (body, edge) = spatial_rail_dimensions(w, d, h, 0.3 + q / 4.);
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
            .unwrap()
            .then(&Transform::translation(Vec3::new(
                -0.8760329497453577 * scale,
                0.21953499003105498 * scale,
                h,
            )));
        let body = copy_under(&body, &pose);
        let (rail, _) = body.edge_curve(edge).unwrap();
        let span = body.edge_interval(edge).unwrap();
        let curvature = (0..=256)
            .map(|i| {
                let d = rail.derivs(span.at(i as f64 / 256.));
                d.d1.cross(d.d2).norm() / d.d1.norm().powi(3)
            })
            .fold(0., f64::max);
        let radius = (0.5920865005189335 * scale)
            .min(d * 0.04)
            .min(h * 0.04)
            .min(0.1 / curvature);
        let rounded = blend_variable(&body, edge, [radius * 0.2, radius * (1.5 + q / 2.)]).unwrap();
        assert_eq!(check(&rounded), []);
        assert_spatial_fillet_tangency(&rounded);
        assert!(mass_properties(&rounded).unwrap().volume < mass_properties(&body).unwrap().volume);
    }
}
