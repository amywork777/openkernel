//! Bounded-process corpus probe. Diagnostics go to stderr; measurements to stdout.
use openkernel_model::mass_properties;
use openkernel_topo::check;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("expected STEP path")?;
    let text = std::fs::read_to_string(path)?;
    let healing = std::env::args().nth(2).as_deref() == Some("--heal");
    let imported = if healing {
        openkernel_step::read_with_tolerance(&text, 1e-7)
    } else {
        openkernel_step::read_text(&text)
    };
    let bodies = match imported {
        Ok(bodies) => bodies,
        Err(original) if healing => return Err(original.into()),
        Err(original) => {
            if !matches!(&original, openkernel_step::Error::Unsupported(feature)
                if feature == "NEXT_ASSEMBLY_USAGE_OCCURRENCE")
            {
                return Err(original.into());
            }
            let graph = openkernel_step::read_graph(&text)?;
            let mut bodies = Vec::new();
            let mut stack = vec![(0, openkernel_math::Transform::IDENTITY)];
            while let Some((assembly, placement)) = stack.pop() {
                for occurrence in &graph.assemblies[assembly] {
                    let transform = occurrence.transform.then(&placement);
                    match occurrence.part {
                        openkernel_step::Component::Body(i) => {
                            let mut body = graph.parts[i].clone();
                            body.transform(&transform);
                            bodies.push(body);
                        }
                        openkernel_step::Component::Assembly(i) => stack.push((i, transform)),
                    }
                }
            }
            bodies
        }
    };
    println!("{{\"bodies\":{},\"parts\":[", bodies.len());
    for (i, body) in bodies.iter().enumerate() {
        if i > 0 {
            println!(",");
        }
        let c = body.census();
        let faults = check(body).len();
        print!(
            "{{\"faces\":{},\"edges\":{},\"vertices\":{},\"faults\":{}",
            c.faces, c.edges, c.vertices, faults
        );
        match mass_properties(body) {
            Ok(m) => print!(
                ",\"volume\":{},\"area\":{},\"centre\":[{},{},{}]",
                m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
            ),
            Err(e) => {
                eprintln!("mass: {e}");
                print!(",\"volume\":null,\"area\":null,\"centre\":null");
            }
        }
        print!("}}");
    }
    println!("]}}");
    Ok(())
}
