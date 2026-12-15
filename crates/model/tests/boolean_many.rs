use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, boolean_many, cylinder, mass_properties, Body,
    BooleanOp::{self, *},
};
use std::f64::consts::PI;

fn properties(body: &Body) -> (f64, f64) {
    assert!(openkernel_topo::check(body).is_empty());
    let m = mass_properties(body).unwrap();
    (m.volume, m.area)
}

fn apply(stock: &Body, tools: &[Body], op: BooleanOp) -> Body {
    boolean_many(stock, tools, op, &Default::default()).unwrap()
}

#[test]
fn patterned_counterbores_preserve_the_floors_and_the_stock() {
    let plate = block(&Frame::world(), 16., 10., 3.).unwrap();
    let mut tools = Vec::new();
    for x in [-5., 0., 5.] {
        for y in [-2., 2.] {
            let at = |z| Frame::at(Vec3::new(x, y, z));
            tools.push(cylinder(&at(-1.), 0.5, 5.).unwrap());
            tools.push(cylinder(&at(2.), 1., 2.).unwrap());
        }
    }
    let batch = apply(&plate, &tools, Subtract);
    let sequential = tools.iter().fold(plate.clone(), |body, t| {
        boolean(&body, t, Subtract, &Default::default()).unwrap()
    });
    let (volume, area) = properties(&batch);
    let (other, surface) = properties(&sequential);
    assert!((volume - other).abs() < 1e-8 && (area - surface).abs() < 1e-8);
    assert!((volume - (480. - 6. * PI * 1.5)).abs() < 1e-8);
    // Two sidewalls per hole, less the two mouth disks, plus the annular floor.
    assert!((area - (476. + 6. * PI * 3.5)).abs() < 1e-8);
    assert!((properties(&plate).0 - 480.).abs() < 1e-10);
    assert_eq!(properties(&apply(&plate, &[], Unite)), properties(&plate));
}

#[test]
fn overlapping_tools_remove_the_lens_once() {
    let stock = block(&Frame::world(), 8., 8., 2.).unwrap();
    let tools = [-0.5, 0.5].map(|x| cylinder(&Frame::at(Vec3::new(x, 0., -1.)), 1., 4.).unwrap());
    let lens = 2. * PI / 3. - 3_f64.sqrt() / 2.;
    for (op, volume) in [
        (Intersect, 2. * lens),
        (Subtract, 128. - 2. * (2. * PI - lens)),
        (Unite, 128. + 2. * (2. * PI - lens)),
    ] {
        let actual = properties(&apply(&stock, &tools, op)).0;
        assert!((actual - volume).abs() < 1e-8, "{op:?} {actual}");
    }
}

#[test]
fn rotated_gasket_ports_leave_a_thin_outer_ligament() {
    let (outer, bore, port, h) = (0.03, 0.012, 0.0035, 0.002);
    let disk = cylinder(&Frame::world(), outer, h).unwrap();
    let drill = |x, y, r| cylinder(&Frame::at(Vec3::new(x, y, -h)), r, 3. * h).unwrap();
    for step in 0..12 {
        let phase = (step as f64 + 0.37) * PI / 24.;
        let mut tools = vec![drill(0., 0., bore)];
        for i in 0..4 {
            let (s, c) = (phase + i as f64 * PI / 2.).sin_cos();
            let reach = outer - port - 2e-7;
            tools.push(drill(c * reach, s * reach, port));
        }
        let part = apply(&disk, &tools, Subtract);
        let (v, a) = properties(&part);
        let section = PI * (outer * outer - bore * bore - 4. * port * port);
        let perimeter = 2. * PI * (outer + bore + 4. * port);
        assert!((v - section * h).abs() < 1e-14);
        assert!((a - 2. * section - perimeter * h).abs() < 1e-12);
    }
}
