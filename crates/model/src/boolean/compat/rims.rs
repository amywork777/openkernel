//! A coincident shoulder can retain different trimming circles on the
//! wall and cap. Keep both in the topology, with a measured local tolerance.
use super::*;
use openkernel_geom::Circle;
use openkernel_topo::EdgeId;

fn install(b: &mut Body, edge: EdgeId, wall: Circle, cap: Circle) -> Option<()> {
    let gap = wall.centre.distance(cap.centre) + (wall.radius - cap.radius).abs();
    if !(tol::LINEAR..BAND).contains(&gap) {
        return None;
    }
    let old = b.edge(edge).curve?;
    let sense = b.curve(old).sense;
    let [mut first, mut second] = b.edge(edge).fins[..] else {
        return None;
    };
    let support = |fin| {
        b.face(b.fin_face(fin))
            .surface
            .and_then(|s| b.surface(s).def.as_basic())
    };
    if matches!(support(first), Some(Surface::Plane(_))) {
        std::mem::swap(&mut first, &mut second);
    }
    if !matches!(support(first), Some(Surface::Cylinder(_)))
        || !matches!(support(second), Some(Surface::Plane(_)))
    {
        return None;
    }
    // The cylindrical trace represents the common edge for tessellation.
    b.set_edge_fin_order(edge, &[first, second]).ok()?;
    b.set_edge_curve(edge, None);
    b.set_edge_tolerance(edge, Some(gap + tol::LINEAR)).ok()?;
    for (fin, circle) in [(first, wall), (second, cap)] {
        let id = b.add_curve(Curve::Circle(circle), sense * b.fin(fin).sense);
        b.set_fin_curve(fin, Some(id));
    }
    b.discard_if_unused(old);
    Some(())
}

fn ring(b: &Body, edge: EdgeId) -> Option<Circle> {
    let (Curve::Circle(c), _) = b.edge_curve(edge)? else {
        return None;
    };
    b.edge_ends(edge).is_none().then_some(*c)
}

// Transfer *both* trims only from an intact cylindrical span with the
// same height as its through cut. A remote shoulder cannot move a rim.
fn exit(b: &mut Body, tool: &Body) -> Option<()> {
    for f in b.faces().collect::<Vec<_>>() {
        let Surface::Cylinder(c) = b.surface(b.face(f).surface?).def.as_basic()? else {
            continue;
        };
        let axis = c.axis;
        let fins = b
            .face(f)
            .loops
            .iter()
            .flat_map(|&l| b.loop_(l).fins())
            .collect::<Vec<_>>();
        let [a, z] = fins[..] else { continue };
        let edges = [b.fin(*a).edge, b.fin(*z).edge];
        let [Some(start), Some(end)] = edges.map(|e| ring(b, e)) else {
            continue;
        };
        let offset = |target: Circle| {
            let mut found = tool
                .edges()
                .filter_map(|e| ring(tool, e))
                .filter_map(|source| {
                    let d = source.centre - target.centre;
                    (d.cross(axis).norm() < tol::LINEAR
                        && d.norm() < BAND
                        && source.normal.cross(axis).norm() < tol::ANGULAR
                        && tol::same_length(source.radius, target.radius))
                    .then_some(d.dot(axis))
                });
            let value = found.next()?;
            found.next().is_none().then_some(value)
        };
        let (Some(low), Some(high)) = (offset(start), offset(end)) else {
            continue;
        };
        if low.abs() < tol::LINEAR || !tol::same_length(low, high) {
            continue;
        }
        for (edge, mut wall) in edges.into_iter().zip([start, end]) {
            let cap = wall;
            wall.centre += axis * low;
            install(b, edge, wall, cap)?;
        }
    }
    Some(())
}

fn post(b: &mut Body, stock: &Body) -> Option<()> {
    for e in b.edges().collect::<Vec<_>>() {
        let Some(wall) = ring(b, e) else { continue };
        for rim in stock.edges().filter_map(|id| ring(stock, id)) {
            if rim.centre.distance(wall.centre) < tol::LINEAR
                && (tol::LINEAR..BAND).contains(&(rim.radius - wall.radius))
            {
                return install(
                    b,
                    e,
                    wall,
                    Circle {
                        radius: rim.radius,
                        ..wall
                    },
                );
            }
        }
    }
    None
}

pub(super) fn cut(stock: &Body, tool: &Body, options: &BooleanOptions) -> Option<Body> {
    let cut = |a: &Body, b: &Body| boolean(a, b, BooleanOp::Subtract, options).ok();
    let (base, is_post) = match round_exit(stock, tool) {
        Some(bit) => (cut(stock, &bit)?, false),
        None => {
            // Remove the post flush with the supporting plane first.
            // Fusing nearly identical cutters can leave a spurious
            // annulus only a few modelling tolerances wide.
            let flat = cut(stock, &drilled_post(stock, tool)?)?;
            (cut(&flat, tool)?, true)
        }
    };
    let mut result = base.clone();
    let retained = if is_post {
        post(&mut result, stock)
    } else {
        exit(&mut result, tool)
    };
    Some(if retained.is_some() && check(&result).is_empty() {
        result
    } else {
        base
    })
}
