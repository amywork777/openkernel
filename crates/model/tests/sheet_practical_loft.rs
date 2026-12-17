use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::*;

fn bezier(p: Vec<Vec3>) -> NurbsCurve {
    let d = p.len() - 1;
    NurbsCurve::new(d, KnotVector::bezier(d, 0., 1.).unwrap(), p, None).unwrap()
}

fn support(b: &Body) -> &NurbsSurface {
    let f = b.faces().next().unwrap();
    let Surface::Nurbs(s) = b
        .surface(b.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}

#[test]
fn interior_and_single_guides_preserve_whole_sections_and_rails() {
    let sections: Vec<_> = [0., 0.5, 1.]
        .into_iter()
        .map(|v| bezier(vec![Vec3::new(0., v, 0.), Vec3::new(1., v, 0.)]))
        .collect();
    for parameters in [vec![0.2, 0.8], vec![0.5], vec![0., 0.5, 1.]] {
        let guides = parameters
            .iter()
            .map(|&u| SheetGuide {
                parameter: u,
                curve: bezier(vec![
                    Vec3::new(u, 0., 0.),
                    Vec3::new(u, 1. / 3., (1. + u) / 6.),
                    Vec3::new(u, 2. / 3., -(1. + u) / 6.),
                    Vec3::new(u, 1., 0.),
                ]),
            })
            .collect();
        let options = SheetLoftOptions {
            guides,
            parameters: Some(vec![0., 0.5, 1.]),
            ..Default::default()
        };
        let body = loft_sheet(&sections, &options).unwrap();
        let s = support(&body);
        assert!(openkernel_topo::check(&body).is_empty());
        for i in 0..=20 {
            for j in 0..=20 {
                let (u, v) = (i as f64 / 20., j as f64 / 20.);
                let amplitude = if parameters.len() == 1 { 1.5 } else { 1. + u };
                assert!(
                    s.point(u, v)
                        .distance(Vec3::new(u, v, amplitude * v * (v - 0.5) * (v - 1.)))
                        < 1e-10
                );
            }
        }
        assert!(!tessellate(&body, &FacetOptions::new(0.01, 0.15))
            .unwrap()
            .triangles
            .is_empty());
    }
    let mut options = SheetLoftOptions::default();
    options.guides.push(SheetGuide {
        parameter: 0.5,
        curve: bezier(vec![Vec3::new(0.5, 0., 0.), Vec3::new(0.5, 1., 1.)]),
    });
    assert!(loft_sheet(&sections, &options).is_err());
}

#[test]
fn open_lofts_make_different_rational_section_spaces_compatible() {
    let a = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::ZERO, Vec3::new(0.5, 1., 0.), Vec3::X],
        Some(vec![1., 0.7, 1.]),
    )
    .unwrap();
    let b = a
        .transformed(&Transform::translation(Vec3::Z * 3.))
        .elevated(3)
        .unwrap()
        .insert_knot(0.3)
        .unwrap();
    let loft = loft_sheet(&[a.clone(), b.clone()], &SheetLoftOptions::default()).unwrap();
    let s = support(&loft);
    for i in 0..=31 {
        let u = i as f64 / 31.;
        assert!(s.point(u, 0.).distance(a.point(u)) < 1e-12);
        assert!(s.point(u, 1.).distance(b.point(u)) < 1e-12);
    }
}
