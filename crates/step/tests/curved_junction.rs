use openkernel_geom::{Curve, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, loft, mass_properties, subtract, unite, LoftOptions,
};
use openkernel_topo::check;
use std::f64::consts::PI;

#[test]
fn a_rolled_loft_hub_intersection_survives_step() {
    let hub = cylinder(&Frame::world(), 28., 14.).unwrap();
    let bore = cylinder(&Frame::at(-Vec3::Z), 10.08, 16.).unwrap();
    let hub = subtract(&hub, &bore).unwrap();
    let edges: Vec<_> = hub.edges().collect();
    let hub = blend_edges(&hub, &edges, 1.2).unwrap();
    let mut result = vec![hub];
    for i in 0..1 {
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
    assert_eq!(roots.len(), 1);
    let rounded = blend_edges(&body, &roots, 0.1).unwrap();
    let xt = openkernel_xt::write_text(&[&rounded], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    openkernel_topo::compare(&rounded, &copy).unwrap();
    let before = mass_properties(&rounded).unwrap();
    let step = openkernel_step::write_text(&rounded, openkernel_step::Schema::Ap214).unwrap();
    // Every curved patch carries explicit UV boundary data, so exchange
    // consumers need not reconstruct all traces from dense space splines.
    for surface in step.lines().filter(|l| l.contains("B_SPLINE_SURFACE")) {
        let id = surface.split('=').next().unwrap();
        assert!(step.contains(&format!("PCURVE('',{id},")));
    }
    for scale in [1.0_f64, 0.001] {
        let declared = if scale == 1. {
            step.clone()
        } else {
            step.replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)")
        };
        let back = openkernel_step::read_text(&declared).unwrap().remove(0);
        assert_eq!(check(&back), []);
        let after = mass_properties(&back).unwrap();
        assert!((before.volume * scale.powi(3) / after.volume - 1.).abs() < 1e-7);
        assert!((before.area * scale.powi(2) / after.area - 1.).abs() < 1e-7);
        assert!((before.centre * scale).distance(after.centre) < 1e-6 * scale);
    }
}
