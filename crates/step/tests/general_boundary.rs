use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    block, copy_under, cylinder, mass_properties, subtract, tessellate, torus, unite,
};
use openkernel_step::{read_general_boundary, write_general_boundary, write_text, Schema};
use openkernel_topo::{check, BodyKind};

#[test]
fn general_boundary_exchange_preserves_contacts_without_claiming_material_regions() {
    let a = cylinder(&Frame::world(), 1., 3.).unwrap();
    let b = cylinder(&Frame::at(Vec3::X * 2.), 1., 3.).unwrap();
    let bridge = block(&Frame::at(Vec3::new(1., 0., -0.2)), 4., 2., 0.4).unwrap();
    let line = unite(&unite(&a, &bridge).unwrap(), &b).unwrap();
    let cavity = subtract(
        &torus(&Frame::world(), 3., 1.).unwrap(),
        &torus(&Frame::at(Vec3::Z * 0.4), 3.3, 0.5).unwrap(),
    )
    .unwrap();
    let vertex = subtract(
        &cylinder(&Frame::at(-Vec3::Z * 2.), 1., 4.).unwrap(),
        &cylinder(&Frame::from_z(-Vec3::X * 2., Vec3::X).unwrap(), 1., 4.).unwrap(),
    )
    .unwrap();
    for body in [line, cavity, vertex] {
        let reflected = copy_under(
            &body,
            &Transform::reflection(Vec3::X, Vec3::new(1., 2., 3.)).unwrap(),
        );
        for body in [body, reflected] {
            assert!(write_text(&body, Schema::Ap242).is_err());
            assert!(write_general_boundary(&body, Schema::Ap203).is_err());
            let c = body.census();
            let area = mass_properties(&body).unwrap().area;
            let radial: Vec<_> = body.edges().map(|e| body.edge(e).fins.len()).collect();
            for schema in [Schema::Ap214, Schema::Ap242] {
                let mut text = write_general_boundary(&body, schema).unwrap();
                assert!(text.contains("NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION"));
                assert!(!text.contains("MANIFOLD_SOLID_BREP"));
                for _ in 0..2 {
                    let copy = read_general_boundary(&text).unwrap().remove(0);
                    assert_eq!(check(&copy), []);
                    assert_eq!(copy.kind(), BodyKind::General);
                    assert!(!copy.is_volume_boundary());
                    assert!(copy.regions().all(|r| !copy.region(r).solid));
                    let d = copy.census();
                    assert!(d.faces >= c.faces && d.edges >= c.edges);
                    assert_eq!(d.vertices, c.vertices);
                    let mut uses: Vec<_> = copy
                        .edges()
                        .map(|e| copy.edge(e).fins.len())
                        .filter(|&n| n > 2)
                        .collect();
                    let mut original: Vec<_> = radial.iter().copied().filter(|&n| n > 2).collect();
                    uses.sort();
                    original.sort();
                    assert_eq!(uses, original);
                    let m = mass_properties(&copy).unwrap();
                    assert_eq!(m.volume, 0.);
                    assert!((m.area / area - 1.).abs() < 1e-9);
                    let mesh = tessellate(&copy, &Default::default()).unwrap();
                    assert!(mesh.is_balanced());
                    assert!(
                        (mesh.volume() / mass_properties(&body).unwrap().volume - 1.).abs() < 0.01
                    );
                    text = write_general_boundary(&copy, schema).unwrap();
                }
            }
        }
    }
}

#[test]
fn whole_torus_contact_seams_split_in_either_periodic_direction() {
    use openkernel_geom::Circle;
    use openkernel_topo::Sense;
    for along_u in [false, true] {
        for sense in [Sense::Positive, Sense::Negative] {
            let mut body = torus(&Frame::world(), 3., 1.).unwrap();
            body.set_kind(BodyKind::General);
            let face = body.faces().next().unwrap();
            let circle = if along_u {
                Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 4.).unwrap()
            } else {
                Circle::new(Vec3::X * 3., -Vec3::Y, Vec3::X, 1.).unwrap()
            };
            let c = body.add_curve(circle, sense);
            let e = body.add_edge(None, Some(c));
            body.add_loop(face, &[(e, Sense::Positive)]).unwrap();
            body.add_loop(face, &[(e, Sense::Negative)]).unwrap();
            assert_eq!(check(&body), []);
            let expected = mass_properties(&body).unwrap();
            let text = write_general_boundary(&body, Schema::Ap242).unwrap();
            let copy = read_general_boundary(&text).unwrap().remove(0);
            assert_eq!(copy.faces().count(), 2);
            assert_eq!(copy.edges().count(), 2);
            assert_eq!(check(&copy), []);
            assert!((mass_properties(&copy).unwrap().area / expected.area - 1.).abs() < 1e-10);
            let mesh = tessellate(&copy, &Default::default()).unwrap();
            assert!(mesh.is_balanced());
            assert!((mesh.volume() / expected.volume - 1.).abs() < 0.01);
        }
    }
}

#[test]
fn partial_ellipses_carry_traces_on_both_incident_cylinders() {
    let r = 0.20569254454600738;
    let a = cylinder(&Frame::at(-Vec3::Z * 2. * r), r, 4. * r).unwrap();
    let b = cylinder(
        &Frame::from_z(-Vec3::X * 2. * r, Vec3::X).unwrap(),
        r,
        4. * r,
    )
    .unwrap();
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.5199956416887058)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            0.028020988500866984,
            0.09851777010181898,
            0.5590143738456057,
        )));
    let body = subtract(&copy_under(&a, &t), &copy_under(&b, &t)).unwrap();
    let text = write_general_boundary(&body, Schema::Ap242).unwrap();
    // Four ellipse arcs, each with a trace on both cylinder charts.
    assert_eq!(text.matches("=PCURVE(").count(), 8);
    assert_eq!(text.matches("=CYLINDRICAL_SURFACE(").count(), 2);
    let copy = read_general_boundary(&text).unwrap().remove(0);
    assert_eq!(check(&copy), []);
    assert!(
        (mass_properties(&copy).unwrap().area / mass_properties(&body).unwrap().area - 1.).abs()
            < 1e-10
    );
}

#[test]
fn general_boundary_declares_local_vertex_accuracy_as_shared_uncertainty() {
    let w = 0.1593174122337191;
    let h = 0.21925192416283755;
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 2.278742528043533)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            -0.0703916657612319,
            -0.037_319_047_486_375_99,
            h,
        )));
    let mut body = subtract(
        &copy_under(&cylinder(&Frame::world(), 2. * w, h).unwrap(), &t),
        &copy_under(
            &cylinder(&Frame::at(Vec3::new(w, 0., -h)), w, 3. * h).unwrap(),
            &t,
        ),
    )
    .unwrap();
    // Analytic tangency now avoids the former double-root roundoff here.
    // Declare a local tolerance explicitly so this exchange test does not
    // depend on the intersection solver producing an inaccurate vertex.
    let vertex = body.vertices().next().unwrap();
    body.set_vertex_tolerance(vertex, Some(4. * body.res_linear()))
        .unwrap();
    let tolerance = body
        .vertices()
        .map(|v| body.vertex_tolerance(v))
        .fold(0., f64::max);
    assert!(tolerance > body.res_linear());
    let text = write_general_boundary(&body, Schema::Ap242).unwrap();
    let copy = read_general_boundary(&text).unwrap().remove(0);
    assert_eq!(check(&copy), []);
    assert!(copy.res_linear() >= 2. * tolerance);
    assert!(copy.vertices().all(|v| copy.vertex(v).tolerance.is_none()));
    assert_eq!(copy.vertices().count(), body.vertices().count());
    assert!(
        (mass_properties(&copy).unwrap().area / mass_properties(&body).unwrap().area - 1.).abs()
            < 1e-8
    );
}
