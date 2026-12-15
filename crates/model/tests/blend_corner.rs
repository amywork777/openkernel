use openkernel_geom::{Curve, Surface};
use openkernel_math::Frame;
use openkernel_model::{blend_corner, blend_edges, block, mass_properties, tessellate};
use openkernel_topo::{check, Body};

fn verify(body: &Body) {
    verify_seams(body, 9);
}
fn verify_seams(body: &Body, count: usize) {
    assert_eq!(check(body), []);
    let mut seams = 0;
    for e in body.edges() {
        let Some((Curve::Nurbs(c), _)) = body.edge_curve(e) else {
            continue;
        };
        seams += 1;
        let faces = body.faces_of_edge(e);
        for t in (0..=10).map(|k| k as f64 / 10.).chain([0.00001, 0.99999]) {
            let p = c.point(t);
            let normal = |f| {
                let s = body
                    .surface(body.face(f).surface.unwrap())
                    .def
                    .as_basic()
                    .unwrap();
                assert!(s.signed_distance(p).abs() < body.res_linear());
                s.normal_near(p).unwrap() * body.face_orientation(f).unwrap().sign()
            };
            let a = normal(faces[0]);
            let b = normal(faces[1]);
            assert!(a.distance(b) < 1e-5, "{p:?} {a:?} {b:?}");
        }
    }
    assert_eq!(seams, count);
    assert!(tessellate(body, &Default::default()).unwrap().is_closed());
}

#[test]
fn unequal_rounds_meet_smoothly() {
    let b = block(&Frame::world(), 6., 8., 10.).unwrap();
    let v = b.vertices().next().unwrap();
    let edges = b.edges_at(v);
    let rounds = [(edges[0], 0.55), (edges[1], 0.7), (edges[2], 0.9)];
    let out = blend_corner(&b, v, rounds).unwrap();
    verify(&out);
    for (e, r) in rounds {
        let [p, q] = b.edge_ends(e).unwrap().map(|v| b.position(v));
        assert!(out.faces().any(|f| matches!(out.surface(out.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Cylinder(c)) if c.radius==r && c.axis.cross(q-p).norm()<1e-8)));
    }
    let volume = mass_properties(&out).unwrap().volume;
    let uniform = |r| {
        mass_properties(&blend_edges(&b, &edges, r).unwrap())
            .unwrap()
            .volume
    };
    assert!(uniform(0.9) < volume && volume < uniform(0.55), "{volume}");
}

#[test]
fn concave_corner() {
    use openkernel_math::Vec3;
    use openkernel_model::subtract;
    let outer = block(&Frame::at(Vec3::new(0., 0., -1.)), 10., 10., 10.).unwrap();
    let inner = block(&Frame::world(), 6., 6., 6.).unwrap();
    let body = subtract(&outer, &inner).unwrap();
    let v = body.vertices().find(|&v| body.position(v).z == 0.).unwrap();
    let edges = body.edges_at(v);
    let out = blend_corner(
        &body,
        v,
        [(edges[0], 0.5), (edges[1], 0.9), (edges[2], 0.7)],
    )
    .unwrap();
    verify(&out);
    assert!(mass_properties(&out).unwrap().volume > 784.);
}

#[test]
fn radius_assignment_is_by_edge_and_handles_both_handednesses() {
    use openkernel_topo::compare;
    let b = block(&Frame::world(), 6., 8., 10.).unwrap();
    let e = b.edges().next().unwrap();
    for v in b.edge_ends(e).unwrap() {
        let edges = b.edges_at(v);
        let [a, b1, c] = [edges[0], edges[1], edges[2]];
        let first = blend_corner(&b, v, [(a, 0.35), (b1, 0.75), (c, 0.75)]).unwrap();
        let second = blend_corner(&b, v, [(c, 0.75), (a, 0.35), (b1, 0.75)]).unwrap();
        compare(&first, &second).unwrap();
        verify(&first);
        assert!(blend_corner(&b, v, [(a, 0.75), (a, 0.35), (b1, 0.75)]).is_err());
        assert!(blend_corner(&b, v, [(a, 0.75), (c, f64::NAN), (b1, 0.75)]).is_err());
        assert!(blend_corner(&b, v, [(a, 0.75), (c, 7.), (b1, 0.75)]).is_err());
    }
}

#[test]
fn corner_rounds_end_in_oblique_ellipses() {
    use openkernel_math::Vec3;
    use openkernel_model::{extrude, Profile};
    let profile = Profile::polygon(
        -Vec3::Y,
        &[
            Vec3::ZERO,
            Vec3::X * 5.,
            Vec3::new(5., 0., 6.),
            Vec3::Z * 4.,
        ],
    )
    .unwrap();
    let body = extrude(&profile, -Vec3::Y * 4.).unwrap();
    let v = body
        .vertices()
        .find(|&v| body.position(v) == Vec3::ZERO)
        .unwrap();
    let edges = body.edges_at(v);
    let rounds = [(edges[0], 0.4), (edges[1], 0.75), (edges[2], 0.6)];
    let out = blend_corner(&body, v, rounds).unwrap();
    verify(&out);
    let arc = out
        .edges()
        .find(|&e| matches!(out.edge_curve(e), Some((Curve::Ellipse(_), _))))
        .unwrap();
    let span = out.edge_interval(arc).unwrap();
    let (curve, _) = out.edge_curve(arc).unwrap();
    for i in 0..=12 {
        let p = curve.point(span.at(i as f64 / 12.));
        assert!((p.z - 4. - 0.4 * p.x).abs() < 1e-9);
    }
}

#[test]
fn three_radii_at_obtuse_and_acute_corners() {
    use openkernel_math::Vec3;
    use openkernel_model::{extrude, Profile};
    for (slant, rise) in [
        (-1.5, Vec3::Z * 5.),
        (1.5, Vec3::Z * 5.),
        (0.8, Vec3::new(0.7, -0.6, 5.)),
    ] {
        let offset = Vec3::new(slant, 5., 0.);
        let x = Vec3::X * 6.;
        let profile = Profile::polygon(Vec3::Z, &[Vec3::ZERO, x, x + offset, offset]).unwrap();
        let body = extrude(&profile, rise).unwrap();
        let v = body
            .vertices()
            .find(|&v| body.position(v) == Vec3::ZERO)
            .unwrap();
        let edges = body.edges_at(v);
        let rounds = [(edges[0], 0.6), (edges[1], 0.75), (edges[2], 0.5)];
        let out = blend_corner(&body, v, rounds).unwrap();
        verify(&out);
        assert!(mass_properties(&out).unwrap().volume < 150.);
    }
}

#[test]
fn three_distinct_radii_at_a_mixed_corner() {
    use openkernel_math::Vec3;
    use openkernel_model::subtract;
    let blank = block(&Frame::world(), 4., 4., 3.).unwrap();
    let cutter = block(&Frame::at(Vec3::new(2., 2., -1.)), 4., 4., 5.).unwrap();
    let ell = subtract(&blank, &cutter).unwrap();
    let stock = block(&Frame::at(-Vec3::Z), 8., 8., 6.).unwrap();
    let inverse = subtract(&stock, &ell).unwrap();
    for body in [&ell, &inverse] {
        for z in [0., 3.] {
            let corner = Vec3::Z * z;
            let v = body
                .vertices()
                .find(|&v| body.position(v).distance(corner) < 1e-8)
                .unwrap();
            let mut rounds = body
                .edges_at(v)
                .into_iter()
                .map(|e| {
                    let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
                    let d = b - a;
                    let radius = if d.x.abs() > 1. {
                        0.18
                    } else if d.y.abs() > 1. {
                        0.25
                    } else {
                        0.4
                    };
                    (e, radius)
                })
                .collect::<Vec<_>>();
            rounds.reverse();
            let rounds: [_; 3] = rounds.try_into().unwrap();
            let out = blend_corner(body, v, rounds).unwrap();
            assert_eq!(check(&out), []);
            assert!(tessellate(&out, &Default::default()).unwrap().is_closed());
            assert!(mass_properties(&out).unwrap().volume > 0.);
            for (e, r) in rounds {
                let [p, q] = body.edge_ends(e).unwrap().map(|v| body.position(v));
                assert!(out.faces().any(|f|matches!(out.surface(out.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Cylinder(c)) if (c.radius-r).abs()<1e-8 && c.axis.cross(p-q).norm()<1e-8)));
            }
            verify_seams(&out, 4);
        }
    }
}

#[test]
fn oblique_mixed_corners() {
    use openkernel_math::Vec3;
    use openkernel_model::{extrude, subtract, Profile};
    let points = [(0., 0.), (4., 0.), (4., 2.), (2., 2.), (2., 4.), (0., 4.)]
        .map(|(x, y)| Vec3::new(x, y, 0.));
    let rise = Vec3::new(0.7, -0.4, 4.);
    let part = extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), rise).unwrap();
    let stock = block(&Frame::at(Vec3::new(2., 2., -1.)), 10., 10., 6.).unwrap();
    let cavity = subtract(&stock, &part).unwrap();
    for body in [&part, &cavity] {
        for p in [points[3], points[3] + rise] {
            let v = body
                .vertices()
                .find(|&v| body.position(v).distance(p) < 1e-8)
                .unwrap();
            let edges = body.edges_at(v);
            let primary = *edges
                .iter()
                .find(|&&e| {
                    body.edge_ends(e)
                        .unwrap()
                        .iter()
                        .any(|&w| (body.position(w).z - p.z).abs() > 1.)
                })
                .unwrap();
            for side in [0.16, 0.28] {
                let expected = blend_corner(
                    body,
                    v,
                    [0, 1, 2].map(|i| {
                        let e = edges[i];
                        (e, if e == primary { 0.28 } else { side })
                    }),
                )
                .unwrap();
                let pair = openkernel_model::blend_vertex(body, v, primary, [0.28, side]).unwrap();
                openkernel_topo::compare(&expected, &pair).unwrap();
                if side == 0.28 {
                    let single = blend_edges(body, &edges, side).unwrap();
                    openkernel_topo::compare(&expected, &single).unwrap();
                }
                verify_seams(&pair, 4);
            }
            let rounds = [0, 1, 2].map(|i| (edges[i], [0.18, 0.24, 0.32][i]));
            let out = blend_corner(body, v, rounds).unwrap();
            verify_seams(&out, 4);
            for (e, r) in rounds {
                let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
                assert!(out.faces().any(|f| matches!(out.surface(out.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Cylinder(c)) if (c.radius-r).abs()<1e-8 && c.axis.cross(a-b).norm()<1e-8)));
            }
        }
    }
}
