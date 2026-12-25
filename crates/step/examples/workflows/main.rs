//! Runs one CAD workflow of `tests/workflows` and writes what it makes.
//!
//!     workflows strip|s-curve|classic CASES.txt CASE_ID OUT.step [--by-hand]
//!
//! Prints one JSON line: the status, the kernel's own volume and area, and
//! how long the modelling took. `--by-hand` draws the sketch's rounds as
//! arcs instead of asking the kernel for them.
mod classic;
mod plan;
mod s_curve;
mod strip;

use openkernel_model::mass_properties;
use openkernel_step::{write_text, Schema};
use openkernel_topo::{check, Body};
use plan::Result;
use std::time::Instant;

fn build(words: &[String]) -> Result<Body> {
    let by_hand = words.iter().any(|w| w == "--by-hand");
    match words[0].as_str() {
        suite @ ("s-curve" | "strip") => {
            let cases = plan::read(&std::fs::read_to_string(&words[1])?)?;
            let case = cases
                .iter()
                .find(|c| c.id == words[2])
                .ok_or("no such case")?;
            if suite == "strip" {
                strip::build(case)
            } else {
                s_curve::build(case, by_hand)
            }
        }
        "classic" => classic::build(&std::fs::read_to_string(&words[1])?, &words[2]),
        other => Err(format!("no workflow called {other}").into()),
    }
}

fn main() -> Result<()> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let start = Instant::now();
    let made = build(&words);
    let seconds = start.elapsed().as_secs_f64();
    match made {
        Err(error) => {
            let reason = error.to_string().replace('\\', "/").replace('"', "'");
            println!("{{\"status\":\"refused\",\"seconds\":{seconds},\"reason\":\"{reason}\"}}");
        }
        Ok(body) => {
            let faults = check(&body).len();
            let mass = mass_properties(&body).map_or("null,\"own_area\":null".into(), |m| {
                format!("{},\"own_area\":{}", m.volume, m.area)
            });
            // The outlines are in millimetres; the writer declares metres.
            let step = write_text(&body, Schema::Ap242)
                .map(|t| t.replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)"));
            let written = match step {
                Ok(text) => {
                    std::fs::write(&words[3], text)?;
                    "ok".to_string()
                }
                Err(error) => format!("STEP writer: {error}").replace('"', "'"),
            };
            println!(
                "{{\"status\":\"made\",\"seconds\":{seconds},\"own_faults\":{faults},\"own_volume\":{mass},\"step\":\"{written}\"}}"
            );
        }
    }
    Ok(())
}
