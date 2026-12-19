fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = std::fs::read_to_string(std::env::args().nth(1).ok_or("missing input")?)?;
    if let Some(face) = std::env::args().nth(2) {
        return inspect(&source, face.parse()?);
    }
    for mesh in openkernel_step::read_tessellated(&source)? {
        if std::env::var_os("FACETED_SOLID").is_some() {
 let body=mesh.to_faceted_solid()?;
 let mass=openkernel_model::mass_properties(&body)?;
 eprintln!("FACETED_SOLID census {:?} volume {} area {}",body.census(),mass.volume,mass.area);
 std::fs::write(".referee/takeover/ftc08-faceted.step",openkernel_step::write_text(&body,openkernel_step::Schema::Ap242)?)?;
 }
 for point in mesh.points {
            println!("v {} {} {}", point.x, point.y, point.z);
        }
        for [a, b, c] in mesh.triangles {
            println!("f {a} {b} {c}");
        }
    }
    Ok(())
}

fn inspect(source: &str, number: usize) -> Result<(), Box<dyn std::error::Error>> {
    let imported = openkernel_step::read_for_healing(source, 1e-7)?;
    let body = openkernel_model::heal_body(&imported[0], &Default::default())?.body;
    let face = body.faces().nth(number).ok_or("missing face")?;
    let support = body.surface(body.face(face).surface.ok_or("missing support")?).def.as_basic().ok_or("invalid support")?;
    for &loop_id in &body.face(face).loops {
        let fins = body.loop_(loop_id).fins();
        for (i, &fin) in fins.iter().enumerate() {
            let edge = body.fin(fin).edge;
            let interval = body.edge_interval(edge).ok_or("bad edge interval")?;
            let (curve, _) = body.edge_curve(edge).ok_or("no curve")?;
            let types = |curve: &openkernel_geom::Curve| format!("{:?}", curve).split('(').next().unwrap().to_string();
            let ends = if body.fin(fin).sense.is_positive() { [interval.start, interval.end] } else { [interval.end, interval.start] };
            let pts = ends.map(|p| curve.point(p));
            let fin_ends = body.fin_curve(fin).zip(body.fin_interval(fin)).map(|((c, _), s)| [c.point(s.start), c.point(s.end)]);
            let mut bounds=vec![];
            for j in 0..=16 {
                let p = curve.point(interval.at(f64::from(j)/16.0));
                let (u,v)=support.parameters_of(p);
                bounds.push((u,v,p.distance(support.point(u,v))));
            }
            println!("{i} {edge:?} {fin:?} {}, {ends:?}, points {pts:?}, fin ends {fin_ends:?}, sample {bounds:?}", types(curve));
        }
    }
    Ok(())
}
