//! Bounded-process corpus probe. Diagnostics go to stderr; measurements to stdout.
use openkernel_model::{heal_body, mass_properties, HealOptions};
use openkernel_topo::check;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("expected STEP path")?;
    let text = std::fs::read_to_string(path)?;
    let args: Vec<_> = std::env::args().collect();
    let healing = args.iter().any(|a| a == "--heal");
    let budget = if let Some(i) = args.iter().position(|a| a == "--budget") {
        if !healing {
            return Err("--budget requires --heal".into());
        }
        args.get(i + 1)
            .ok_or("expected repair budget")?
            .parse::<f64>()?
    } else {
        1e-7
    };
    let imported = if healing {
        openkernel_step::read_for_healing(&text, 1e-7)
    } else {
        openkernel_step::read_text(&text)
    };
    let bodies = match imported {
        Ok(bodies) => bodies,
        Err(original) => {
            if !matches!(&original, openkernel_step::Error::Unsupported(feature)
                if feature == "NEXT_ASSEMBLY_USAGE_OCCURRENCE")
            {
                return Err(original.into());
            }
            let graph = if healing {
                openkernel_step::read_graph_for_healing(&text, 1e-7)?
            } else {
                openkernel_step::read_graph(&text)?
            };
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
    let mut reports = Vec::new();
    let bodies = if healing {
        let mut healed = Vec::new();
        for body in &bodies {
            let result = heal_body(
                body,
                &HealOptions {
                    tolerance: budget,
                    tiny_edge: budget,
                    sliver_width: budget,
                    ..Default::default()
                },
            )?;
            reports.push(result.report);
            healed.push(result.body);
        }
        healed
    } else {
        bodies
    };
    if let Some(i) = args.iter().position(|a| a == "--export") {
        let target = args.get(i + 1).ok_or("expected export path")?;
        std::fs::write(
            target,
            openkernel_step::write_parts(
                &bodies.iter().collect::<Vec<_>>(),
                openkernel_step::Schema::Ap214,
            )?,
        )?;
    }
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
        if let Some(r) = reports.get(i) {
            print!(",\"healing\":{{\"before_faults\":{},\"after_faults\":{},\"sewn_edges\":{},\"welded_vertices\":{},\"merged_tiny_edges\":{},\"merged_sliver_faces\":{},\"repaired_orientations\":{},\"split_vertices\":{},\"split_edge_fans\":{},\"split_shells\":{},\"reconstructed_splines\":{},\"reparameterized_splines\":{},\"rebuilt_pcurves\":{},\"rejected_repairs\":{}}}", r.before_faults.len(),r.after_faults.len(),r.sewn_edges,r.welded_vertices,r.merged_tiny_edges,r.merged_sliver_faces,r.repaired_orientations,r.split_vertices,r.split_edge_fans,r.split_shells,r.reconstructed_splines,r.reparameterized_splines,r.rebuilt_pcurves,r.rejected_repairs);
        }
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
        if args.iter().any(|a| a == "--face-mass") {
            print!(",\"face_properties\":[");
            for (j, face) in body.faces().enumerate() {
                if j > 0 {
                    print!(",");
                }
                let sheet = openkernel_model::extract_sheet(body, &[face])?;
                let m = mass_properties(&sheet)?;
                print!(
                    "{{\"area\":{},\"centre\":[{},{},{}]}}",
                    m.area, m.centre.x, m.centre.y, m.centre.z
                );
            }
            print!("]");
        }
        print!("}}");
    }
    println!("]}}");
    Ok(())
}
