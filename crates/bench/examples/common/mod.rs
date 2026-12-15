use openkernel_model::{mass_properties, Body};
use openkernel_step as step;
use std::{fs, path::Path};

pub fn properties(b: &Body) -> [f64; 5] {
    assert!(openkernel_topo::check(b).is_empty());
    let m = mass_properties(b).unwrap();
    [m.volume, m.area, m.centre.x, m.centre.y, m.centre.z]
}

pub fn verify(b: &Body, expected: [f64; 5]) {
    for (a, e) in properties(b).into_iter().zip(expected) {
        assert!((a - e).abs() < 1e-8);
    }
}

pub fn reload(b: &Body, dir: &Path, name: &str) -> Body {
    let text = step::write_text(b, step::Schema::Ap214).unwrap();
    fs::write(dir.join(name), &text).unwrap();
    let mut parts = step::read_text(&text).unwrap();
    assert_eq!(parts.len(), 1);
    let part = parts.pop().unwrap();
    let expected = properties(b);
    verify(&part, expected);
    let [v, a, x, y, z] = expected;
    println!("{name} {v} {a} {x} {y} {z}");
    part
}
