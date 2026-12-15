//! Repair crossing planar constraints on the shared edge polylines.
//! Different chord grids can consume the wall between disjoint trims.
use super::add_stops;
use crate::cdt::{orient, Point};
use openkernel_geom::{Curve, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId, EdgePolyline};
use std::collections::BTreeMap;

struct Chord {
    edge: EdgeId,
    index: usize,
    uv: [Point; 2],
    xyz: [Vec3; 2],
}

impl Chord {
    fn low(&self, axis: usize) -> f64 {
        self.uv[0][axis].min(self.uv[1][axis])
    }

    fn high(&self, axis: usize) -> f64 {
        self.uv[0][axis].max(self.uv[1][axis])
    }

    fn separates(&self, other: &Self) -> bool {
        let [a, b] = self.uv;
        let [x, y] = other.uv.map(|p| orient(a, b, p));
        (x > 0. && y > 0.) || (x < 0. && y < 0.)
    }

    fn split(
        &self,
        body: &Body,
        lines: &[Option<EdgePolyline>],
        other: &Self,
        stops: &mut BTreeMap<EdgeId, Vec<f64>>,
    ) {
        let Some((curve, _)) = body.edge_curve(self.edge) else {
            return;
        };
        if matches!(curve, Curve::Line(_)) {
            return;
        }
        let ts = &lines[self.edge.index()].as_ref().unwrap().parameters;
        let (lo, hi) = (ts[self.index], ts[self.index + 1]);
        let mid = 0.5 * (lo + hi);
        let cuts = stops.entry(self.edge).or_default();
        // Place support exactly opposite a nearby keyway corner or
        // bore sample. Lift its angle into this particular arc.
        if let Curve::Circle(circle) = curve {
            use std::f64::consts::TAU;
            for p in other.xyz {
                if circle.centre.distance(p) < circle.radius {
                    let t = circle.parameter_of(p);
                    let t = t + TAU * ((mid - t) / TAU).round();
                    if t > lo.min(hi) && t < lo.max(hi) {
                        cuts.push(t);
                    }
                }
            }
        }
        cuts.push(mid);
    }
}

pub(super) fn refine(body: &Body, lines: &mut [Option<EdgePolyline>]) {
    // All changes in a round are simultaneous. A split can affect
    // another loop or the face across an edge. Bound retries for
    // invalid input and let the normal CDT checks report failure.
    let mut comparisons = 4_000_000;
    let mut splits = 65_536;
    for _ in 0..16 {
        let mut stops = BTreeMap::new();
        for face in body.faces() {
            let face = body.face(face);
            let Some(Surface::Plane(plane)) =
                face.surface.and_then(|s| body.surface(s).def.as_basic())
            else {
                continue;
            };
            let mut chords = Vec::new();
            for &ring in &face.loops {
                for &fin in body.loop_(ring).fins() {
                    let edge = body.fin(fin).edge;
                    let Some(line) = &lines[edge.index()] else {
                        continue;
                    };
                    for (index, pair) in line.points.windows(2).enumerate() {
                        let mut xyz = [pair[0], pair[1]];
                        if let Some([a, b]) = body.edge(edge).ends {
                            if index == 0 {
                                xyz[0] = body.position(a);
                            }
                            if index + 2 == line.points.len() {
                                xyz[1] = body.position(b);
                            }
                        }
                        let uv = xyz.map(|p| {
                            let (u, v) = plane.parameters_of(p);
                            [u, v]
                        });
                        chords.push(Chord {
                            edge,
                            index,
                            uv,
                            xyz,
                        });
                    }
                }
            }
            chords.sort_unstable_by(|a, b| a.low(0).total_cmp(&b.low(0)));
            for (i, a) in chords.iter().enumerate() {
                for b in &chords[i + 1..] {
                    if b.low(0) > a.high(0) {
                        break;
                    }
                    if comparisons == 0 {
                        return;
                    }
                    comparisons -= 1;
                    if a.high(1) < b.low(1)
                        || b.high(1) < a.low(1)
                        || a.uv.iter().any(|p| b.uv.contains(p))
                        || a.separates(b)
                        || b.separates(a)
                    {
                        continue;
                    }
                    if splits == 0 {
                        return;
                    }
                    splits -= 1;
                    a.split(body, lines, b, &mut stops);
                    b.split(body, lines, a, &mut stops);
                }
            }
        }
        let mut changed = false;
        for (edge, mut ts) in stops {
            let line = lines[edge.index()].as_mut().unwrap();
            let n = line.points.len();
            if n >= 100_000 {
                continue;
            }
            ts.truncate(100_000 - n);
            add_stops(
                body.edge_curve(edge).unwrap().0,
                line,
                body.res_linear(),
                ts,
            );
            changed |= n != line.points.len();
        }
        if !changed {
            break;
        }
    }
}
