use openkernel_geom::{Curve, Surface};
use openkernel_math::Frame;
use openkernel_model::{blend_corner, blend_edges, block, mass_properties, tessellate};
use openkernel_topo::{check, Body};

fn verify(body: &Body) {
    assert_eq!(check(body), []);
    let mut seams = 0;
    for e in body.edges() {
        let Some((Curve::Nurbs(c), _)) = body.edge_curve(e) else {
            continue;
        };
        seams += 1;
        let faces = body.faces_of_edge(e);
        for k in 0..=10 {
            let p = c.point(k as f64 / 10.);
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
    assert_eq!(seams, 9);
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
