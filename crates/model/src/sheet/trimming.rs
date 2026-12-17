use super::{bad, finish, Body, BodyKind, Curve, ModelError, NurbsCurve, Sense, Surface};
use openkernel_geom::{SpCurve, TrimmedCurve};

/// Replace a single face's boundary with closed UV spline wires. Coordinates
/// are (u,v,0); outer wires run counterclockwise and holes clockwise in the
/// support chart. The support is retained. Wires must be simple and disjoint;
/// the topology/outline checker validates closure and region orientation, but
/// this operation does not certify absence of all spline self-intersections.
pub fn trim_sheet_wires(sheet: &Body, wires: &[Vec<NurbsCurve>]) -> Result<Body, ModelError> {
    super::editing::inherit(sheet, wire_sheet(super::editing::support(sheet)?, wires)?)
}

pub(super) fn wire_sheet(surface: &Surface, wires: &[Vec<NurbsCurve>]) -> Result<Body, ModelError> {
    surface.validate()?;
    if wires.is_empty() || wires.iter().any(Vec::is_empty) {
        return Err(bad("trim wires cannot be empty"));
    }
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let sid = body.add_surface(surface.clone(), Sense::Positive);
    let face = body.add_face(Some(sid), Sense::Positive, shell, shell);
    for wire in wires {
        for uv in wire {
            for p in uv.points() {
                if p.z != 0. {
                    return Err(bad("UV trim coordinates must have z=0"));
                }
                for (t, range) in [(p.x, surface.u_range()), (p.y, surface.v_range())] {
                    if !range.periodic && (t < range.interval.low || t > range.interval.high) {
                        return Err(bad("trim leaves the support domain"));
                    }
                }
            }
        }
        let starts: Vec<_> = wire.iter().map(|c| c.point(c.domain().low)).collect();
        for (i, c) in wire.iter().enumerate() {
            let end = c.point(c.domain().high);
            let start = starts[(i + 1) % wire.len()];
            let mut delta = [end.x - start.x, end.y - start.y];
            for (d, range) in delta.iter_mut().zip([surface.u_range(), surface.v_range()]) {
                if let Some(period) = range.period() {
                    *d -= period * (*d / period).round();
                }
            }
            if delta.iter().any(|d| d.abs() > 1e-10) {
                return Err(bad("UV trim wire is not closed"));
            }
        }
        let ring = wire.len() == 1
            && SpCurve::new(surface.clone(), wire[0].clone())?
                .range()
                .period()
                .is_some();
        let vertices: Vec<_> = if ring {
            Vec::new()
        } else {
            starts
                .iter()
                .map(|p| {
                    let p = body.add_point(surface.point(p.x, p.y));
                    body.add_vertex(p)
                })
                .collect()
        };
        let mut uses = Vec::new();
        for (i, uv) in wire.iter().enumerate() {
            let curve: Curve = match surface {
                Surface::Plane(p) => {
                    let n = NurbsCurve::new(
                        uv.degree(),
                        uv.knots().clone(),
                        uv.points()
                            .iter()
                            .map(|t| p.derivs(t.x, t.y).point)
                            .collect(),
                        uv.weights().map(<[f64]>::to_vec),
                    )?
                    .with_periodic(ring || uv.is_periodic())?;
                    n.into()
                }
                _ => SpCurve::new(surface.clone(), uv.clone())?.into(),
            };
            let curve = if ring {
                curve
            } else {
                TrimmedCurve::new(curve, uv.domain().low, uv.domain().high)?.into()
            };
            let id = body.add_curve(curve, Sense::Positive);
            let ends = if ring {
                None
            } else {
                Some([vertices[i], vertices[(i + 1) % vertices.len()]])
            };
            let edge = body.add_edge(ends, Some(id));
            uses.push((edge, Sense::Positive));
        }
        body.add_loop(face, &uses)
            .map_err(|_| bad("trim wire does not close"))?;
    }
    // Source metadata is inherited only after this temporary body returns.
    super::fit_size_box(&mut body)?;
    finish(body)
}
