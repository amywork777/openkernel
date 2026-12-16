use openkernel_geom::{Curve, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, loft, mass_properties, subtract, tessellate, unite, FacetOptions,
    LoftOptions,
};
use openkernel_topo::check;
use std::f64::consts::PI;

#[test]
fn lofted_blades_fuse_and_blend_to_a_cylindrical_hub() {
    let hub = cylinder(&Frame::world(), 28., 14.).unwrap();
    let bore = cylinder(&Frame::at(-Vec3::Z), 10.08, 16.).unwrap();
    let hub = subtract(&hub, &bore).unwrap();
    let edges: Vec<_> = hub.edges().collect();
    let hub = blend_edges(&hub, &edges, 1.2).unwrap();
    let mut result = vec![hub];
    for i in 0..3 {
        let a = i as f64 * 2. * PI / 32.;
        let radial = Vec3::new(a.cos(), a.sin(), 0.);
        let tangent = Vec3::Z.cross(radial);
        let sections: Vec<_> = (0..7)
            .map(|j| {
                let t = j as f64 / 6.;
                let twist = -0.6 + 1.05 * t;
                let x = tangent * twist.cos() + Vec3::Z * twist.sin();
                {
                    let c = radial * (26. + 40. * t)
                        + Vec3::Z * (7. + 6. * t * t)
                        + tangent * (6. * t * t);
                    let y = radial.cross(x);
                    let points = (0..35)
                        .map(|k| {
                            let a = 2. * PI * ((k + 31) % 32) as f64 / 32.;
                            c + x * ((3. + 2. * t) * a.cos())
                                + y * ((1.0 - 0.4 * t) * a.sin() + 2. * a.sin().powi(2))
                        })
                        .collect();
                    Curve::Nurbs(
                        NurbsCurve::new(
                            3,
                            KnotVector::new((0..39).map(|k| k as f64 - 3.).collect()).unwrap(),
                            points,
                            None,
                        )
                        .unwrap(),
                    )
                }
            })
            .collect();
        result.push(
            loft(
                &sections,
                &LoftOptions {
                    align: false,
                    ..Default::default()
                },
            )
            .unwrap(),
        );
    }

    let mut body = result[0].clone();
    for blade in &result[1..] {
        let before = mass_properties(&body).unwrap().volume;
        let next = unite(&body, blade).unwrap();
        assert_eq!(check(&next), []);
        assert_eq!(next.regions().filter(|&r| next.region(r).solid).count(), 1);
        let after = mass_properties(&next).unwrap().volume;
        assert!(after > before && after < before + mass_properties(blade).unwrap().volume);
        body = next;
    }
    let roots: Vec<_> = body
        .edges()
        .filter(|&e| {
            let faces = body.faces_of_edge(e);
            let surfaces: Vec<_> = faces
                .iter()
                .map(|&f| {
                    body.surface(body.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                })
                .collect();
            surfaces.iter().any(|s| matches!(s, Surface::Nurbs(_)))
                && surfaces.iter().any(|s| matches!(s, Surface::Cylinder(_)))
        })
        .collect();
    assert_eq!(roots.len(), 3);
    // A larger ball makes adjacent contact rings cross on the hub.
    // Reject the complete request without returning overlapping faces.
    assert!(matches!(
        blend_edges(&body, &roots, 0.4),
        Err(openkernel_model::BlendError::TooLarge(_))
    ));
    let rounded = blend_edges(&body, &roots, 0.1).unwrap();
    let serial = roots
        .iter()
        .try_fold(body.clone(), |b, &e| blend_edges(&b, &[e], 0.1))
        .unwrap();
    openkernel_topo::compare(&rounded, &serial).unwrap();
    assert_eq!(check(&rounded), []);
    assert!(mass_properties(&rounded).unwrap().volume > mass_properties(&body).unwrap().volume);
    // New strip boundaries meet both supports tangentially, including
    // chart joins whose parameter speed changes across the knot.
    let mut contacts = 0;
    for edge in rounded.edges() {
        let faces = rounded.faces_of_edge(edge);
        if !faces.iter().any(|&f| !body.contains(f)) {
            continue;
        }
        contacts += 1;
        let (curve, _) = rounded.edge_curve(edge).unwrap();
        let span = rounded.edge_interval(edge).unwrap();
        for i in 0..=64 {
            let p = curve.point(span.at(i as f64 / 64.));
            let normals: Vec<_> = faces
                .iter()
                .map(|&f| {
                    let surface = rounded
                        .surface(rounded.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = surface.parameters_of(p);
                    assert!(surface.point(u, v).distance(p) < rounded.res_linear());
                    rounded.face_normal(f, u, v).unwrap()
                })
                .collect();
            assert!(normals[0].distance(normals[1]) < 2e-5);
        }
    }
    assert_eq!(contacts, 6);
    assert!(tessellate(&rounded, &FacetOptions::new(0.1, 0.15))
        .unwrap()
        .is_closed());
}
