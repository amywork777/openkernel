use openkernel_geom::{Curve, TrimmedCurve};
use openkernel_math::Frame;
use openkernel_model::{block, cylinder, mass_properties};
use openkernel_step::{read_text, write_text, Schema};

#[test]
fn accurate_analytic_edge_trims_keep_their_path_through_xt_then_step() {
    for mut body in [
        block(&Frame::world(), 2., 3., 4.).unwrap(),
        cylinder(&Frame::world(), 2., 4.).unwrap(),
    ] {
        let before = mass_properties(&body).unwrap();
        for e in body.edges().collect::<Vec<_>>() {
            let (basis, sense) = body.edge_curve(e).unwrap();
            let t = body.edge_interval(e).unwrap();
            let trim =
                TrimmedCurve::new(basis.clone(), t.start.min(t.end), t.start.max(t.end)).unwrap();
            let c = body.add_curve(Curve::Trimmed(trim), sense);
            body.set_edge_curve(e, Some(c));
        }
        let file = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let restored = openkernel_xt::read_text(&file).unwrap().remove(0);
        openkernel_topo::compare(&body, &restored).unwrap();
        for schema in [Schema::Ap203, Schema::Ap214] {
            let text = write_text(&restored, schema).unwrap();
            let part = read_text(&text).unwrap().remove(0);
            let after = mass_properties(&part).unwrap();
            assert!((after.volume - before.volume).abs() < 1e-9);
            assert!((after.area - before.area).abs() < 1e-9);
            assert_eq!(body.census().edges, part.census().edges);
        }
    }
}
