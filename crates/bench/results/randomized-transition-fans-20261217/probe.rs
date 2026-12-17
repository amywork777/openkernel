use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cone, cylinder, intersect, mass_properties, sphere, tessellate, unite,
    FacetOptions,
};
use openkernel_topo::check;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let values: Vec<f64> = text
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    let mut it = values.into_iter();
    let n = it.next().unwrap() as usize;
    let mode = it.next().unwrap() as usize;
    let radius = it.next().unwrap();
    let origin = Vec3::new(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
    let axis = Vec3::new(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
    let frame = Frame::from_z(origin, axis).unwrap();
    let mut walls = Vec::new();
    for _ in 0..n {
        let kind = it.next().unwrap() as usize;
        let normal = frame.vector(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let tangent = frame.vector(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let r = it.next().unwrap();
        let slope = it.next().unwrap();
        let wall = match kind {
            0 => sphere(&Frame::at(origin - normal * r), r),
            1 => cylinder(
                &Frame::from_z(origin - normal * r - tangent * (3. * r), tangent).unwrap(),
                r,
                6. * r,
            ),
            _ => {
                let alpha: f64 = slope.atan();
                let a = tangent * alpha.cos() - normal * alpha.sin();
                let radial = normal * alpha.cos() + tangent * alpha.sin();
                let centre = origin - radial * r;
                let height = 6. * r;
                cone(
                    &Frame::from_z(centre - a * (height / 2.), a).unwrap(),
                    r - slope * height / 2.,
                    r + slope * height / 2.,
                    height,
                )
            }
        };
        match wall {
            Ok(w) => walls.push(w),
            Err(e) => {
                println!("RESULT source_primitive {e:?}");
                return;
            }
        }
    }
    println!("STAGE source_boolean");
    let initial = if mode == 0 {
        intersect(&walls[0], &walls[1])
    } else {
        unite(&walls[0], &walls[1])
    };
    let source = initial.and_then(|b| walls[2..].iter().try_fold(b, |b, w| intersect(&b, w)));
    let body = match source {
        Ok(b) => b,
        Err(e) => {
            println!("RESULT source_boolean {e:?}");
            return;
        }
    };
    if !check(&body).is_empty() {
        println!("RESULT source_topology {:?}", check(&body));
        return;
    }
    let valences: Vec<_> = body.vertices().map(|v| body.edges_at(v).len()).collect();
    println!("SOURCE valences {valences:?} census {:?}", body.census());
    if !body.vertices().any(|v| {
        body.edges_at(v).len() == n && body.position(v).distance(origin) < 100. * body.res_linear()
    }) {
        println!("RESULT source_missing_fan");
        return;
    }
    let input = body.clone();
    let source = mass_properties(&body).unwrap();
    println!("SOURCE_VALID volume {} area {}", source.volume, source.area);
    println!("STAGE blend");
    let rounded = match blend_edges(&body, &body.edges().collect::<Vec<_>>(), radius) {
        Ok(b) => b,
        Err(e) => {
            openkernel_topo::compare(&body, &input).unwrap();
            println!("RESULT blend_reject {e:?}");
            return;
        }
    };
    openkernel_topo::compare(&body, &input).unwrap();
    println!("STAGE native_validation");
    if !check(&rounded).is_empty()
        || rounded
            .regions()
            .filter(|&r| rounded.region(r).solid)
            .count()
            != 1
    {
        println!("RESULT native_topology");
        return;
    }
    match tessellate(&rounded, &FacetOptions::new(radius * 0.1, 0.15)) {
        Ok(m) if m.is_closed() => {}
        other => {
            println!("RESULT mesh_invalid {:?}", other.err());
            return;
        }
    }
    let mut gap: f64 = 0.;
    let mut normal: f64 = 0.;
    for e in rounded.edges() {
        let (curve, _) = rounded.edge_curve(e).unwrap();
        let span = rounded.edge_interval(e).unwrap();
        let fs = rounded.faces_of_edge(e);
        if fs.len() != 2 {
            println!("RESULT native_incidence");
            return;
        }
        for i in 0..=32 {
            let p = curve.point(span.at(i as f64 / 32.));
            let ns: Vec<_> = fs
                .iter()
                .map(|&f| {
                    let s = rounded
                        .surface(rounded.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    gap = gap.max(s.point(u, v).distance(p));
                    rounded.face_normal(f, u, v).unwrap()
                })
                .collect();
            normal = normal.max(ns[0].distance(ns[1]));
        }
    }
    println!("CONTACT gap {gap} normal {normal}");
    if gap > rounded.res_linear() || normal >= 2e-5 {
        println!("RESULT native_contact");
        return;
    }
    let m = mass_properties(&rounded).unwrap();
    println!("V {} A {}", m.volume, m.area);
    println!("STAGE exchange");
    let xt = match openkernel_xt::write_text(&[&rounded], &Default::default()) {
        Ok(t) => t,
        Err(e) => {
            println!("RESULT xt_write {e:?}");
            return;
        }
    };
    let bodies = match openkernel_xt::read_text(&xt) {
        Ok(b) => b,
        Err(e) => {
            println!("RESULT xt_read {e:?}");
            return;
        }
    };
    if bodies.len() != 1 || openkernel_topo::compare(&rounded, &bodies[0]).is_err() {
        println!("RESULT xt_compare");
        return;
    }
    let step = match openkernel_step::write_text(&rounded, openkernel_step::Schema::Ap242) {
        Ok(t) => t,
        Err(e) => {
            println!("RESULT step_write {e:?}");
            return;
        }
    };
    let bodies = match openkernel_step::read_text(&step) {
        Ok(b) => b,
        Err(e) => {
            println!("RESULT step_read {e:?}");
            return;
        }
    };
    if bodies.len() != 1 || !check(&bodies[0]).is_empty() {
        println!("RESULT step_topology");
        return;
    }
    let mv = mass_properties(&bodies[0]).unwrap().volume;
    if (mv - m.volume).abs() > 1e-8 * m.volume.abs() {
        println!("RESULT step_mass");
        return;
    }
    std::fs::write(format!("{}.xt", args[2]), xt).unwrap();
    std::fs::write(format!("{}.step", args[2]), step).unwrap();
    println!("RESULT native_exchange_pass");
}
