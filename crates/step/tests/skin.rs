//! Smooth sections with unequal knots and weights, and a path sweep.
use openkernel_geom::{Circle, Curve, KnotVector, NurbsCurve};
use openkernel_math::Vec3;
use openkernel_model::{loft, mass_properties, sweep_along, SweepOptions};
use openkernel_step as step;
use openkernel_topo::{check, compare, Body};
use openkernel_xt as xt;
use std::f64::consts::{FRAC_PI_2, TAU};

fn verify(body: Body) {
    round_trip(body, (3, 2, 0));
}

fn round_trip(body: Body, counts: (usize, usize, usize)) -> Body {
    let m = mass_properties(&body).unwrap();
    let text = xt::write_text(&[&body], &Default::default()).unwrap();
    let back = xt::read_text(&text).unwrap().remove(0);
    compare(&body, &back).unwrap();
    let file = step::write_text(&back, step::Schema::Ap214).unwrap();
    let mut parts = step::read_text(&file).unwrap();
    assert_eq!(parts.len(), 1);
    let copy = parts.pop().unwrap();
    let census = copy.census();
    assert_eq!((census.faces, census.edges, census.vertices), counts);
    assert_eq!(check(&copy), []);
    let actual = mass_properties(&copy).unwrap();
    assert!((m.volume / actual.volume - 1.).abs() < 1e-8);
    assert!((m.area / actual.area - 1.).abs() < 1e-8);
    assert!(m.centre.distance(actual.centre) < 1e-8);
    copy
}

fn section(height: f64, count: usize) -> Curve {
    let poles = (0..count + 3)
        .map(|i| {
            let angle = TAU * ((i + count - 1) % count) as f64 / count as f64;
            let r = 2. + 0.25 * (3. * angle).cos();
            Vec3::new(r * angle.cos(), r * angle.sin(), height)
        })
        .collect();
    let knots = KnotVector::new((0..count + 7).map(|i| i as f64 - 3.).collect()).unwrap();
    let weights = (height == 2.).then(|| {
        (0..count + 3)
            .map(|i| 1. + 0.1 * (TAU * (i % count) as f64 / count as f64).cos())
            .collect()
    });
    Curve::Nurbs(NurbsCurve::new(3, knots, poles, weights).unwrap())
}

#[test]
fn unequal_spline_sections_and_a_rational_middle_section() {
    for sections in [
        vec![section(0., 9), section(4., 12)],
        vec![section(0., 9), section(2., 12), section(4., 12)],
    ] {
        verify(loft(&sections, &Default::default()).unwrap());
    }
}

#[test]
fn round_section_on_a_curved_path() {
    let path = Curve::Circle(Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, 4.).unwrap());
    let disk = Curve::Circle(Circle::new(4. * Vec3::X, Vec3::Z, Vec3::Y, 1.).unwrap());
    verify(
        sweep_along(
            &disk,
            &path,
            0.,
            FRAC_PI_2,
            &SweepOptions { tolerance: 1e-6 },
        )
        .unwrap(),
    );
}

#[test]
fn circular_station_between_nonuniform_sections_has_no_crease() {
    let middle = Circle::new(2. * Vec3::Z, Vec3::Z, Vec3::X, 2.).unwrap();
    let stations = [section(0., 9), Curve::Circle(middle), section(4., 12)];
    verify(loft(&stations, &Default::default()).unwrap());
}

#[test]
fn fitted_spline_offsets_keep_the_wall_and_void() {
    use openkernel_model::{hollow, offset_body};
    let prism = loft(&[section(0., 12), section(4., 12)], &Default::default()).unwrap();
    for (body, counts) in [
        (offset_body(&prism, 0.1).unwrap(), (3, 2, 2)),
        (hollow(&prism, 0.1, &[]).unwrap(), (6, 4, 3)),
    ] {
        let text = xt::write_text(&[&body], &Default::default()).unwrap();
        let copy = xt::read_text(&text).unwrap().remove(0);
        compare(&body, &copy).unwrap();
        let file = step::write_text(&copy, step::Schema::Ap214).unwrap();
        let returned = step::read_text(&file).unwrap().remove(0);
        assert_eq!(check(&returned), []);
        let c = returned.census();
        assert_eq!((c.faces, c.edges, c.regions), counts);
        let solid = xt::write_text(&[&returned], &Default::default()).unwrap();
        compare(&returned, &xt::read_text(&solid).unwrap()[0]).unwrap();
    }
}

#[test]
fn blended_spline_rims_keep_weighted_faces_and_closed_edges() {
    use openkernel_geom::Surface;
    use openkernel_model::blend_edges;
    let prism = loft(&[section(0., 12), section(4., 12)], &Default::default()).unwrap();
    let rims: Vec<_> = prism.edges().collect();
    let body = blend_edges(&prism, &rims, 0.2).unwrap();
    let back = round_trip(body, (5, 4, 0));
    let blends = back
        .faces()
        .filter_map(|f| back.surface(back.face(f).surface?).def.as_basic())
        .filter(|s| matches!(s, Surface::Nurbs(n) if n.v_degree() == 2 && n.is_rational()));
    assert_eq!(blends.count(), 2);
}

#[test]
fn closed_sweep_keeps_both_periods_without_a_vertex_loop() {
    let section = Curve::Circle(Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap());
    let path = Curve::Circle(Circle::new(5. * Vec3::X, -Vec3::Y, -Vec3::X, 5.).unwrap());
    let body = sweep_along(&section, &path, 0., TAU, &SweepOptions { tolerance: 1e-6 }).unwrap();
    let copy = round_trip(body, (1, 0, 0));
    let face = copy.face(copy.faces().next().unwrap());
    assert!(face.loops.is_empty());
    let Some(openkernel_geom::Surface::Nurbs(wall)) =
        copy.surface(face.surface.unwrap()).def.as_basic()
    else {
        panic!("expected the swept spline surface");
    };
    assert_eq!(wall.is_periodic(), (true, true));
    assert!(wall.is_rational());
}
