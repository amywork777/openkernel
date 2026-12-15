//! STEP spline variants that omit explicit knot arrays.
use openkernel_geom::{Curve, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::block;
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::Sense;

fn file(kind: &str, rational: bool) -> String {
    let mut b = block(&Frame::world(), 2., 4., 6.).unwrap();
    let cap = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let (xs, knots) = match kind {
        "BEZIER" => (vec![-1., 0., 1.], vec![0., 0., 0., 1., 1., 1.]),
        "UNIFORM" => (vec![-1.5, -0.5, 0.5, 1.5], vec![0., 1., 2., 3., 4., 5., 6.]),
        _ => (vec![-1., -0.5, 0.5, 1.], vec![0., 0., 0., 1., 2., 2., 2.]),
    };
    let n = xs.len();
    let u = NurbsDirection {
        degree: 2,
        count: n,
        knots: KnotVector::new(knots).unwrap(),
    };
    let v = NurbsDirection {
        degree: 1,
        count: 2,
        knots: if kind == "UNIFORM" {
            KnotVector::new(vec![0., 1., 2., 3.]).unwrap()
        } else {
            KnotVector::bezier(1, 0., 1.).unwrap()
        },
    };
    let net = xs
        .iter()
        .flat_map(|&x| [-2., 2.].map(|y| Vec3::new(x, y, 6.)))
        .collect();
    let surf = NurbsSurface::new(u.clone(), v, net, rational.then(|| [1., 2.].repeat(n))).unwrap();
    let sid = b.add_surface(surf, Sense::Positive);
    b.set_face_surface(cap, Some(sid), Sense::Positive);
    let e = b.edges().next().unwrap();
    let [a, z] = b.edge_ends(e).unwrap().map(|v| b.position(v));
    let poles = xs.iter().map(|&x| a.lerp(z, (x + 1.) / 2.)).collect();
    let weights = rational.then(|| {
        if kind == "BEZIER" {
            vec![1., 2., 1.]
        } else {
            vec![1., 1., 2., 2.]
        }
    });
    let c = NurbsCurve::new(2, u.knots, poles, weights).unwrap();
    let cid = b.add_curve(c, Sense::Positive);
    b.set_edge_curve(e, Some(cid));
    let mut file = write_text(&b, Schema::Ap214).unwrap();
    for class in ["SURFACE", "CURVE"] {
        let explicit = format!("B_SPLINE_{class}_WITH_KNOTS");
        let line = file.lines().find(|l| l.contains(&explicit)).unwrap();
        let def = if rational {
            let (left, right) = line.split_once(&explicit).unwrap();
            let (_, tail) = right.split_once(".UNSPECIFIED.)").unwrap();
            format!("{left}{kind}_{class}(){tail}")
        } else {
            let (left, _) = line.split_once(".U.,").unwrap();
            format!(
                "{}.U.);",
                left.replace(&explicit, &format!("{kind}_{class}"))
            )
        };
        file = file.replace(line, &def);
    }
    file
}
#[test]
fn implicit_knots_fix_both_parameter_domains() {
    for (kind, lo, hi, vlow) in [
        ("BEZIER", 0., 1., 0.),
        ("UNIFORM", 2., 4., 1.),
        ("QUASI_UNIFORM", 0., 2., 0.),
    ] {
        for rational in [false, true] {
            let input = file(kind, rational);
            let b = read_text(&input).unwrap().remove(0);
            let s = b
                .surfaces()
                .find_map(|id| match b.surface(id).def.as_basic()? {
                    Surface::Nurbs(n) => Some(n),
                    _ => None,
                })
                .unwrap();
            let c = b
                .curves()
                .find_map(|id| match b.curve(id).def.as_basic()? {
                    Curve::Nurbs(n) => Some(n),
                    _ => None,
                })
                .unwrap();
            assert_eq!(
                (
                    s.u_domain().low,
                    s.u_domain().high,
                    s.v_domain().low,
                    s.v_domain().high
                ),
                (lo, hi, vlow, vlow + 1.)
            );
            assert_eq!(s.u_knots(), c.knots());
            assert_eq!((s.is_rational(), c.is_rational()), (rational, rational));
            let y = if rational { 2. / 3. } else { 0. };
            for i in 0..=20 {
                let t = i as f64 / 20.;
                assert!(
                    s.point(lo + (hi - lo) * t, vlow + 0.5)
                        .distance(Vec3::new(2. * t - 1., y, 6.))
                        < 1e-11
                );
            }
            let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
            openkernel_topo::compare(&b, &openkernel_xt::read_text(&xt).unwrap()[0]).unwrap();
            let explicit = write_text(&b, Schema::Ap214).unwrap();
            assert!(explicit.contains("B_SPLINE_SURFACE_WITH_KNOTS"));
            assert!(read_text(&explicit).is_ok());
        }
    }
}
#[test]
fn refuse_extra_bezier_poles_and_ambiguous_variants() {
    let input = file("QUASI_UNIFORM", true);
    for malformed in [
        input.replace("QUASI_UNIFORM_CURVE", "BEZIER_CURVE"),
        input.replace("QUASI_UNIFORM_SURFACE", "BEZIER_SURFACE"),
        input.replace(
            "QUASI_UNIFORM_CURVE()",
            "QUASI_UNIFORM_CURVE() UNIFORM_CURVE()",
        ),
    ] {
        assert_ne!(input, malformed);
        assert!(read_text(&malformed).is_err());
    }
}
