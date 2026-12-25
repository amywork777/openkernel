//! An edge can outlive every face on one of the surfaces its curve was found
//! with. The body keeps that surface, so that the edge can be exchanged.
use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::*;
use openkernel_step::{read_text, write_text, Error, Schema};
use openkernel_topo::{check, Body, SurfaceId};

/// Half a disc standing on a plate, with a chamfer all round its foot. The
/// flat and the conical chamfer meet in curves found while they were built.
fn chamfered() -> Body {
    let plate = Frame::at(Point3::new(20., 15., -6.));
    let plate = block(&plate, 100., 90., 6.).unwrap();
    let half = Profile::new(
        Point3::new(-12., 0., 0.),
        Vec3::Z,
        &[
            ProfileSide::Line {
                to: Point3::new(12., 0., 0.),
            },
            ProfileSide::Arc {
                to: Point3::new(-12., 0., 0.),
                centre: Vec3::ZERO,
                anticlockwise: true,
            },
        ],
    )
    .unwrap();
    let body = unite(&plate, &extrude(&half, Vec3::Z * 12.).unwrap()).unwrap();
    let foot: Vec<_> = body
        .edges()
        .filter(|&e| {
            let (curve, _) = body.edge_curve(e).unwrap();
            let middle = curve.point(body.edge_interval(e).unwrap().at(0.5));
            middle.z.abs() < 1e-9 && middle.norm() < 12.5
        })
        .collect();
    assert_eq!(foot.len(), 2);
    chamfer_edges(&body, &foot, 3.).unwrap()
}

fn carriers<'a>(curve: &'a Curve, out: &mut Vec<&'a Surface>) {
    match curve {
        Curve::Trimmed(t) => carriers(t.basis(), out),
        Curve::Sp(s) => out.push(s.surface()),
        Curve::Intersection(i) => out.extend(i.surfaces()),
        _ => (),
    }
}

#[test]
fn a_solid_keeps_the_support_of_an_edge_that_outlives_its_faces() {
    let body = chamfered();
    assert!(check(&body).is_empty());
    let mass = mass_properties(&body).unwrap();
    assert!((mass.volume - 57023.64791475464).abs() < 1e-7 * mass.volume);
    assert!((mass.area - 20925.02344269369).abs() < 1e-7 * mass.area);

    let mut needed = Vec::new();
    for c in body.curves() {
        carriers(body.curve(c).def.as_basic().unwrap(), &mut needed);
    }
    let holds = |s: SurfaceId, def| body.surface(s).def.as_basic() == Some(def);
    for &def in &needed {
        assert!(body.surfaces().any(|s| holds(s, def)));
    }
    let kept: Vec<_> = body
        .surfaces()
        .filter(|&s| !body.faces().any(|f| body.face(f).surface == Some(s)))
        .filter(|&s| needed.iter().any(|&def| holds(s, def)))
        .collect();
    assert!(!kept.is_empty());

    let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let step = write_text(&body, Schema::Ap242).unwrap();
    for restored in [
        openkernel_xt::read_text(&xt).unwrap().remove(0),
        read_text(&step).unwrap().remove(0),
    ] {
        assert!(check(&restored).is_empty());
        assert_eq!(restored.faces().count(), body.faces().count());
        let again = mass_properties(&restored).unwrap();
        assert!((again.volume - mass.volume).abs() < 1e-7 * mass.volume);
        assert!((again.area - mass.area).abs() < 1e-7 * mass.area);
    }

    // A body that has lost the surface is still refused.
    let mut missing = body.clone();
    for s in kept {
        assert!(missing.discard_if_unused(s));
    }
    assert!(matches!(
        write_text(&missing, Schema::Ap242),
        Err(Error::Unsupported(s)) if s == "missing curve support"
    ));
    assert!(openkernel_xt::write_text(&[&missing], &Default::default()).is_err());
}
