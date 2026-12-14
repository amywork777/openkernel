use openkernel_corpus::profiles::elliptical_loft;
use openkernel_geom::Surface;
use openkernel_math::Vec3;
use openkernel_topo::{check, compare, Body};

fn sections(b: &Body) {
    let faults = check(b);
    assert!(faults.is_empty(), "{faults:?}");
    let s = b
        .surfaces()
        .find_map(|s| match b.surface(s).def.as_basic()? {
            Surface::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    assert!(s.is_rational());
    assert_eq!(s.is_periodic(), (true, false));
    for j in 0..=16 {
        let t = j as f64 / 16.;
        for i in 0..=64 {
            let p = s.point(i as f64 / 16., t);
            let x = (p.x - t) / (2. + t);
            let y = (p.y - 2. * t * t) / (1. + t * t);
            assert!((p.z - 4. * t).abs() < 1e-12);
            assert!((x * x + y * y - 1.).abs() < 1e-12);
            let n = s.normal(i as f64 / 16., t).unwrap();
            // Implicit gradient of x²+y² along the moving ellipse.
            let nx = x / (2. + t);
            let ny = y / (1. + t * t);
            let nz = -(nx * (1. + x) + ny * (4. * t + 2. * t * y)) / 4.;
            assert!(n.distance(Vec3::new(nx, ny, nz).normalized().unwrap()) < 1e-11);
        }
    }
    for v in [0., 0.25, 0.5, 1.] {
        for u in [0.001, 0.01, 0.05, 3.95, 3.99, 3.999] {
            let p = s.point(u, v);
            let (a, b) = s.parameters_of(p);
            let d = p.distance(s.point(a, b));
            assert!(d < 1e-9, "uv {u} {v} -> {a} {b} distance {d}");
        }
    }
    // Integrate 4π(2+t)(1+t²) and its first moments about each plane.
    let m = openkernel_model::mass_properties(b).unwrap();
    assert!(
        (m.volume - 41. * std::f64::consts::PI / 3.).abs() < 1e-8,
        "{m:?}"
    );
    assert!(
        m.centre.distance(Vec3::new(122., 178., 488.) / 205.) < 1e-8,
        "{m:?}"
    );
}

#[test]
fn rational_loft_retains_elliptical_sections_through_both_formats() {
    let b = elliptical_loft();
    sections(&b);
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&text).unwrap().remove(0);
    compare(&b, &xt).unwrap();
    sections(&xt);
    let file = openkernel_step::write_text(&xt, openkernel_step::Schema::Ap214).unwrap();
    let step = openkernel_step::read_text(&file).unwrap().remove(0);
    sections(&step);
}

// An open UV spline goes once round the periodic support. This is an
// accurate edge with a single 3D curve, not a pair of tolerant fin curves.
fn parameter_rim() -> Body {
    use openkernel_geom::{Curve, KnotVector, NurbsCurve, SpCurve};
    use openkernel_topo::Sense;
    let mut body = elliptical_loft();
    let wall = body
        .surfaces()
        .find_map(|id| {
            let s = body.surface(id).def.as_basic()?;
            matches!(s, Surface::Nurbs(_)).then(|| s.clone())
        })
        .unwrap();
    let edge = body
        .edges()
        .find(|&e| body.edge_curve(e).unwrap().0.point(0.).z == 4.)
        .unwrap();
    let uv = NurbsCurve::new(
        2,
        KnotVector::from_distinct(&[0., 1.], &[3, 3]).unwrap(),
        vec![Vec3::Y, Vec3::new(2., 1., 0.), Vec3::new(4., 1., 0.)],
        Some(vec![1., 0.75, 1.]),
    )
    .unwrap();
    let curve = body.add_curve(Curve::Sp(SpCurve::new(wall, uv).unwrap()), Sense::Positive);
    body.set_edge_curve(edge, Some(curve));
    body
}

#[test]
fn xt_keeps_a_rational_parameter_curve_attached_to_an_accurate_ring() {
    let b = parameter_rim();
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let raw = openkernel_xt::rewrite_text(&text).unwrap();
    let copy = openkernel_xt::read_text(&raw).unwrap().remove(0);
    compare(&b, &copy).unwrap();
    check_rim(&copy);
}

fn check_rim(body: &Body) {
    let sp = body
        .edges()
        .find_map(|e| {
            let (openkernel_geom::Curve::Sp(sp), _) = body.edge_curve(e)? else {
                return None;
            };
            assert!(body.edge(e).tolerance.is_none());
            assert!(body.edge_ends(e).is_none());
            Some(sp)
        })
        .unwrap();
    assert_eq!(sp.uv_curve().weights().unwrap(), [1., 0.75, 1.]);
    for k in 0..=64 {
        let p = sp.point(k as f64 / 64.);
        assert!((p.z - 4.).abs() < 1e-12);
        let q = (p.x - 1.).powi(2) / 9. + (p.y - 2.).powi(2) / 4.;
        assert!((q - 1.).abs() < 1e-12);
    }
}

#[test]
fn step_uses_the_same_rational_surface_for_the_edge_and_face() {
    for schema in [
        openkernel_step::Schema::Ap203,
        openkernel_step::Schema::Ap214,
    ] {
        let file = openkernel_step::write_text(&parameter_rim(), schema).unwrap();
        assert_eq!(file.matches("RATIONAL_B_SPLINE_SURFACE(").count(), 1);
        assert_eq!(file.matches("PCURVE(").count(), 1);
        let b = openkernel_step::read_text(&file).unwrap().remove(0);
        check_rim(&b);
        let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        check_rim(&openkernel_xt::read_text(&xt).unwrap().remove(0));
        for bad in [
            file.replace("CONTEXT(2)", "CONTEXT(3)"),
            file.replace("POINT('',(2.0,1.0))", "POINT('',(2.0,1.2))"),
        ] {
            assert_ne!(bad, file);
            assert!(openkernel_step::read_text(&bad).is_err());
        }
    }
}

#[test]
fn tessellated_rational_wall_is_closed_with_positive_volume() {
    for (b, n) in [
        (elliptical_loft(), 41.),
        (parameter_rim(), 41.),
        (openkernel_corpus::profiles::twisted_loft(), 32.),
    ] {
        let mesh =
            openkernel_model::tessellate(&b, &openkernel_model::FacetOptions::new(0.0075, 0.15))
                .unwrap();
        let indices: Vec<_> = mesh
            .triangles
            .iter()
            .map(|tri| tri.map(|j| j as usize))
            .collect();
        let m = openkernel_corpus::mesh::measure_closed(&mesh.points, &indices).unwrap();
        assert_eq!(m.euler, 2);
        let volume = n * std::f64::consts::PI / 3.;
        assert!((m.signed_volume - volume).abs() < volume * 0.01);
    }
}

// A straight ruling connects corresponding locations on the bottom
// ellipse to the top ellipse rotated by a quarter turn. Inverting the
// affine section map recovers a point on the unit circle at any height.
fn twisted_sections(b: &Body) {
    assert!(check(b).is_empty());
    let wall = b
        .surfaces()
        .find_map(|s| match b.surface(s).def.as_basic()? {
            Surface::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    for i in 0..=64 {
        let u = wall.u_domain().at(i as f64 / 64.);
        let a = wall.point(u, 0.);
        let q = wall.point(u, 1.);
        assert!(q.distance(Vec3::new(1. - 2. * a.y, 2. + 1.5 * a.x, 4.)) < 1e-11);
        for j in 0..=16 {
            let t = j as f64 / 16.;
            let p = wall.point(u, t);
            let (x, y) = (p.x - t, p.y - 2. * t);
            let det = 2. * (1. - t).powi(2) + 6. * t * t;
            let c = ((1. - t) * x + 2. * t * y) / det;
            let s = (-3. * t * x + 2. * (1. - t) * y) / det;
            assert!((p.z - 4. * t).abs() < 1e-11);
            assert!((c * c + s * s - 1.).abs() < 1e-11);
            assert!(p.distance(a + (q - a) * t) < 1e-11);
            let (r, h) = wall.parameters_of(p);
            assert!(wall.point(r, h).distance(p) < 1e-8, "{u} {t} -> {r} {h}");
        }
    }
    // Integrals of det and t*det are 8/3 and 5/3 respectively.
    let m = openkernel_model::mass_properties(b).unwrap();
    assert!(
        (m.volume - 32. * std::f64::consts::PI / 3.).abs() < 1e-8,
        "{m:?}"
    );
    assert!(
        m.centre.distance(Vec3::new(1., 2., 4.) * (5. / 8.)) < 1e-8,
        "{m:?}"
    );
}

#[test]
fn twisted_rulings_survive_both_formats() {
    let b = openkernel_corpus::profiles::twisted_loft();
    twisted_sections(&b);
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&text).unwrap().remove(0);
    compare(&b, &xt).unwrap();
    twisted_sections(&xt);
    let file = openkernel_step::write_text(&xt, openkernel_step::Schema::Ap214).unwrap();
    twisted_sections(&openkernel_step::read_text(&file).unwrap()[0]);
}
