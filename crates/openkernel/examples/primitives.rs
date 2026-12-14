//! Builds the three primitive solids, checks them, writes each to an XT text
//! file and reads it back.
//!
//! ```text
//! cargo run -p openkernel --example primitives -- /tmp/openkernel-out
//! ```

use openkernel::math::Frame;
use openkernel::model::{block, cylinder, sphere};
use openkernel::topo::{check, compare};
use openkernel::xt::{read_text, write_text, WriteOptions};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "target/primitives".into()),
    );
    std::fs::create_dir_all(&out)?;
    let frame = Frame::world();
    // Dimensions in metres, the unit of the XT format.
    let solids = [
        ("block", block(&frame, 0.04, 0.03, 0.02)?),
        ("cylinder", cylinder(&frame, 0.01, 0.05)?),
        ("sphere", sphere(&frame, 0.015)?),
    ];
    for (name, body) in &solids {
        let faults = check(body);
        assert!(faults.is_empty(), "{name}: {faults:?}");
        let text = write_text(&[body], &WriteOptions::default())?;
        let path = out.join(format!("{name}.x_t"));
        std::fs::write(&path, &text)?;
        let read = read_text(&std::fs::read_to_string(&path)?)?;
        compare(body, &read[0])?;
        let c = body.census();
        println!(
            "{name:9} {} faces, {} edges, {} vertices -> {} ({} bytes), read back equal",
            c.faces,
            c.edges,
            c.vertices,
            path.display(),
            text.len()
        );
    }
    Ok(())
}
