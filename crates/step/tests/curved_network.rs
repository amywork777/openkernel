use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, intersect, mass_properties, sphere, subtract, tessellate, FacetOptions,
};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare};

#[test]
fn rolling_strips_and_vertex_caps_survive_native_exchange() {
    let convex = [Vec3::Y, Vec3::Z]
        .into_iter()
        .fold(sphere(&Frame::at(Vec3::X * 3.), 8.).unwrap(), |b, axis| {
            intersect(&b, &sphere(&Frame::at(axis * 3.), 8.).unwrap()).unwrap()
        });
    let bores = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .zip([7., 7.2, 7.4])
        .fold(sphere(&Frame::world(), 18.).unwrap(), |b, (axis, r)| {
            subtract(
                &b,
                &cylinder(&Frame::from_z(-axis * 50., axis).unwrap(), r, 100.).unwrap(),
            )
            .unwrap()
        });
    for source in [convex, bores] {
        let edges: Vec<_> = source
            .edges()
            .filter(|&e| source.edge(e).ends.is_some())
            .collect();
        let body = blend_edges(&source, &edges, 0.4).unwrap();
        let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
        compare(&body, &restored).unwrap();
        let step = write_text(&body, Schema::Ap242).unwrap();
        let restored = read_text(&step).unwrap().remove(0);
        assert_eq!(check(&restored), []);
        assert_eq!(restored.census().faces, body.census().faces);
        assert_eq!(
            restored
                .regions()
                .filter(|&r| restored.region(r).solid)
                .count(),
            1
        );
        assert!(tessellate(&restored, &FacetOptions::new(0.05, 0.15))
            .unwrap()
            .is_closed());
        let a = mass_properties(&body).unwrap();
        let b = mass_properties(&restored).unwrap();
        assert!((a.volume - b.volume).abs() < 5e-8 * a.volume);
        assert!((a.area - b.area).abs() < 5e-8 * a.area);
        assert!(a.centre.distance(b.centre) < 1e-7);
    }
}

#[test]
fn multiple_spherical_holes_keep_surface_parameter_traces() {
    use openkernel_step::part21::{parse, Value};
    let body = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().fold(
        sphere(&Frame::world(), 18.).unwrap(),
        |b, axis| {
            subtract(
                &b,
                &cylinder(&Frame::from_z(-axis * 50., axis).unwrap(), 7., 100.).unwrap(),
            )
            .unwrap()
        },
    );
    let step = write_text(&body, Schema::Ap242).unwrap();
    let document = parse(&step).unwrap();
    let mut holes = 0;
    for edge in document
        .data
        .values()
        .flatten()
        .filter(|r| r.name == "EDGE_CURVE")
    {
        let Value::Ref(curve) = &edge.args[3] else {
            panic!("edge geometry")
        };
        let curve = &document.data[curve][0];
        if curve.name != "SURFACE_CURVE" {
            continue;
        }
        let Value::Ref(master) = &curve.args[1] else {
            panic!("space curve")
        };
        if document.data[master][0].name != "CIRCLE" {
            continue;
        }
        let Value::List(traces) = &curve.args[2] else {
            panic!("associated geometry")
        };
        assert!(traces.iter().any(|trace| {
            let Value::Ref(id) = trace else { return false };
            let pc = &document.data[id][0];
            if pc.name != "PCURVE" {
                return false;
            }
            let Value::Ref(support) = &pc.args[1] else {
                return false;
            };
            document.data[support][0].name == "SPHERICAL_SURFACE"
        }));
        holes += 1;
    }
    // The two aligned latitude circles are exact without added pcurves;
    // the four oblique holes require their checked sphere traces.
    assert_eq!(holes, 4);
}
