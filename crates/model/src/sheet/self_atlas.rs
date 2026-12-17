//! Resolve spatial branches on restricted injective supports, assemble in UV.
use super::{bad, Body, ModelError, NurbsSurface, Plane, Surface};
use openkernel_math::{Interval, Vec3};
mod pack;

type Rect = [Interval; 2];

fn hull(a: Rect, b: Rect) -> Rect {
    std::array::from_fn(|i| Interval::new(a[i].low.min(b[i].low), a[i].high.max(b[i].high)))
}
fn adjacent(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a[i].low <= b[i].high && b[i].low <= a[i].high)
}
fn atlas(n: &NurbsSurface) -> Result<Vec<Rect>, ModelError> {
    let mut grids: Vec<_> = [1, 2, 4, 8, 16]
        .into_iter()
        .flat_map(|u| [1, 2, 4, 8, 16].into_iter().map(move |v| [u, v]))
        .filter(|c| *c != [1, 1])
        .collect();
    grids.sort_by_key(|c| c[0] * c[1]);
    for count in grids {
        let mut cells = Vec::new();
        for i in 0..count[0] {
            for j in 0..count[1] {
                cells.push(std::array::from_fn(|axis| {
                    let d = [n.u_domain(), n.v_domain()][axis];
                    let k = [i, j][axis];
                    Interval::new(
                        d.at(k as f64 / count[axis] as f64),
                        d.at((k + 1) as f64 / count[axis] as f64),
                    )
                }));
            }
        }
        if !cells
            .iter()
            .all(|&r| super::certificate::projected_chart(n, r))
        {
            continue;
        }
        // Adjacent rectangles share the parameter diagonal. Prove that their
        // entire convex hull is injective before omitting that singular SSI.
        if cells.iter().enumerate().all(|(i, &a)| {
            cells[i + 1..]
                .iter()
                .all(|&b| !adjacent(a, b) || super::certificate::projected_chart(n, hull(a, b)))
        }) {
            return Ok(cells);
        }
    }
    Err(ModelError::Unsupported("unresolved self arrangement atlas"))
}

pub(super) fn arrange(sheet: &Body, n: &NurbsSurface) -> Result<Body, ModelError> {
    let cells = atlas(n)?;
    let plane: Surface = Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X)?.into();
    let mut flat = super::crossings::flatten(sheet, &plane)?;
    for axis in 0..2 {
        let mut cuts: Vec<_> = cells.iter().map(|c| c[axis].low).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        for cut in cuts.into_iter().skip(1) {
            let d = [n.v_domain(), n.u_domain()][axis];
            let (normal, x) = if axis == 0 {
                (Vec3::X, Vec3::Y)
            } else {
                (Vec3::Y, Vec3::X)
            };
            let tool = super::surface_sheet(
                &Plane::new(normal * cut, normal, x)?.into(),
                Interval::new(d.low - d.length(), d.high + d.length()),
                Interval::new(-1., 1.),
            )?;
            flat = super::imprint_sheet(&flat, &tool)?;
        }
    }
    let mut pieces = Vec::new();
    for face in flat.faces() {
        let patch = super::extract_sheet(&flat, &[face])?;
        // A positive average of boundary points lies inside its convex grid
        // rectangle, including when the face has holes or curved outer trims.
        let points: Vec<_> = patch
            .edges()
            .filter_map(|e| {
                let (curve, _) = patch.edge_curve(e)?;
                let span = patch.edge_interval(e)?;
                Some(curve.point((span.start + span.end) * 0.5))
            })
            .collect();
        if points.is_empty() {
            return Err(bad("atlas face has no boundary curves"));
        }
        let centre = points.iter().copied().fold(Vec3::ZERO, |a, b| a + b) / points.len() as f64;
        let rect = *cells
            .iter()
            .find(|r| (0..2).all(|i| r[i].low < centre[i] && centre[i] < r[i].high))
            .ok_or(bad("atlas face has ambiguous cell"))?;
        let surface: Surface = n.restricted(rect[0], rect[1])?.into();
        pieces.push((rect, super::crossings::lift(patch, &surface, sheet)?));
    }
    let mut arranged = Vec::new();
    for (i, (rect, source)) in pieces.iter().enumerate() {
        let tools: Vec<_> = pieces
            .iter()
            .enumerate()
            .filter_map(|(j, (other, tool))| (i != j && !adjacent(*rect, *other)).then_some(tool))
            .collect();
        // Assemble every remote chart in one operation. A contact can cross
        // tool chart boundaries in the interior of the source; imprinting
        // those fragments one at a time would leave dangling cuts.
        let piece = if tools.is_empty() {
            source.clone()
        } else {
            super::imprint_sheet(source, &pack::tools(&tools)?)?
        };
        for face in piece.faces() {
            let single = super::extract_sheet(&piece, &[face])?;
            arranged.push(super::crossings::flatten(&single, &plane)?);
        }
    }
    let flat = super::sew_sheets(&arranged.iter().collect::<Vec<_>>())?;
    let mut result = super::crossings::lift(flat, &n.clone().into(), sheet)?;
    face_notes(sheet, &mut result)?;
    Ok(result)
}

fn face_notes(source: &Body, result: &mut Body) -> Result<(), ModelError> {
    use openkernel_topo::{Action, Event, Owner};
    let face = source.faces().next().ok_or(bad("empty atlas source"))?;
    let faces: Vec<Owner> = result.faces().map(Into::into).collect();
    for (old, owners) in [(Owner::Body, vec![Owner::Body]), (face.into(), faces)] {
        for &id in source.attributes_of(old) {
            let attr = source.attribute(id);
            let def = source.attribute_def(attr.def);
            let owners = match (owners.len() > 1, def.action(Event::Split)) {
                (true, Action::Delete) => continue,
                (true, Action::Propagate) | (false, _) => &owners[..],
                (true, _) => &owners[..1],
            };
            let def = result
                .add_attribute_def(def.clone())
                .map_err(|_| bad("atlas attribute definition"))?;
            for &owner in owners {
                result
                    .add_attribute(def, owner, attr.fields.clone())
                    .map_err(|_| bad("atlas attribute transfer"))?;
            }
        }
    }
    Ok(())
}
