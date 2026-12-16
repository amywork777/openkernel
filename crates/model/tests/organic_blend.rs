use openkernel_geom::{Curve, Ellipse};
use openkernel_math::Vec3;
use openkernel_model::{blend_variable, loft, mass_properties, LoftOptions};
use openkernel_topo::check;

#[test]
fn variable_round_on_an_elliptical_loft_rim() {
    let sections: Vec<_> = (0..9)
        .map(|j| {
            let t = j as f64 / 8.;
            let wave = (std::f64::consts::PI * t).sin();
            Curve::Ellipse(
                Ellipse::new(
                    Vec3::new((t - 0.5) * 120., 0., 5. * wave),
                    Vec3::X,
                    Vec3::Y,
                    13. + 13. * wave,
                    9. + 8. * wave,
                )
                .unwrap(),
            )
        })
        .collect();
    let blank = loft(&sections, &LoftOptions::default()).unwrap();
    for shell in [false, true] {
        let blank = if shell {
            let top = blank
                .faces()
                .find(|&f| blank.face_normal(f, 0., 0.) == Some(Vec3::X))
                .unwrap();
            openkernel_model::hollow(&blank, 1.4, &[top]).unwrap()
        } else {
            blank.clone()
        };
        let edge = blank.edges().next().unwrap();
        let result = blend_variable(&blank, edge, [1., 2.]).unwrap();
        assert_eq!(check(&result), []);
        assert!(result.is_volume_boundary());
        assert!(mass_properties(&result).unwrap().volume < mass_properties(&blank).unwrap().volume);
        assert!(openkernel_model::tessellate(
            &result,
            &openkernel_model::FacetOptions::new(0.1, 0.15)
        )
        .unwrap()
        .is_closed());
    }
}

#[test]
fn external_collector_junction_rings_blend_as_one_solid() {
    use openkernel_geom::Surface;
    use openkernel_math::Frame;
    use openkernel_model::{
        blend_edges, cylinder, sphere, subtract, tessellate, unite, FacetOptions,
    };
    let mut body = sphere(&Frame::world(), 18.).unwrap();
    for axis in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z] {
        body = unite(
            &body,
            &cylinder(&Frame::from_z(axis * 10., axis).unwrap(), 11., 30.).unwrap(),
        )
        .unwrap();
    }
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        body = subtract(
            &body,
            &cylinder(&Frame::from_z(axis * (-50.), axis).unwrap(), 7., 100.).unwrap(),
        )
        .unwrap();
    }
    let roots: Vec<_> = body
        .edges()
        .filter(|&e| {
            let faces = body.faces_of_edge(e);
            let surface = |f| {
                body.surface(body.face(f).surface.unwrap())
                    .def
                    .as_basic()
                    .unwrap()
            };
            faces
                .iter()
                .any(|&f| matches!(surface(f), Surface::Sphere(_)))
                && faces.iter().any(|&f| {
                    matches!(surface(f), Surface::Cylinder(_))
                        && body.face_orientation(f).unwrap().is_positive()
                })
        })
        .collect();
    assert_eq!(roots.len(), 5);
    let rounded = blend_edges(&body, &roots, 1.2).unwrap();
    assert_eq!(check(&rounded), []);
    assert_eq!(
        rounded
            .regions()
            .filter(|&r| rounded.region(r).solid)
            .count(),
        1
    );
    assert!(mass_properties(&rounded).unwrap().volume > mass_properties(&body).unwrap().volume);
    assert!(tessellate(&rounded, &FacetOptions::new(0.1, 0.15))
        .unwrap()
        .is_closed());
}
