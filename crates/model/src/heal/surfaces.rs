//! Recover a closed parameter chart only after bounding both boundary curves.
use super::curves;
use openkernel_geom::{Curve, NurbsSurface};

pub(super) fn periodic_chart(surface: &NurbsSurface, tolerance: f64) -> Option<NurbsSurface> {
    let current = surface.is_periodic();
    let mut periodic = [current.0, current.1];
    for (axis, held) in periodic.iter_mut().enumerate() {
        if *held {
            continue;
        }
        let domain = if axis == 0 {
            surface.u_domain()
        } else {
            surface.v_domain()
        };
        let a = surface.iso_curve(axis == 1, domain.low).ok()?;
        let b = surface.iso_curve(axis == 1, domain.high).ok()?;
        let (da, db) = (a.domain(), b.domain());
        // Positive rational basis coefficients bound the complete seam,
        // including knot-span excursions between any sample locations.
        *held = curves::bound(
            &Curve::Nurbs(a),
            [da.low, da.high],
            &Curve::Nurbs(b),
            [db.low, db.high],
        )
        .is_some_and(|bound| bound <= tolerance);
    }
    if periodic == [current.0, current.1] {
        return None;
    }
    surface.clone().with_periodic(periodic[0], periodic[1]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{KnotVector, NurbsDirection};
    use openkernel_math::Vec3;

    fn cornered_tube(bulge: f64) -> NurbsSurface {
        let mut points: Vec<_> = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ZERO]
            .into_iter()
            .flat_map(|p| [0., 0.5, 1.].map(|z| p + Vec3::Z * z))
            .collect();
        points[10].x += bulge;
        NurbsSurface::new(
            NurbsDirection {
                degree: 1,
                count: 4,
                knots: KnotVector::new(vec![0., 0., 1., 2., 3., 3.]).unwrap(),
            },
            NurbsDirection {
                degree: 2,
                count: 3,
                knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            },
            points,
            None,
        )
        .unwrap()
    }

    #[test]
    fn closing_a_chart_keeps_its_corner_and_rejects_an_interior_seam_gap() {
        let original = cornered_tube(0.);
        let fixed = periodic_chart(&original, 1e-8).unwrap();
        assert_eq!(fixed.points(), original.points());
        assert_eq!(fixed.is_periodic(), (true, false));
        let a = fixed.normal(1e-5, 0.5).unwrap();
        let b = fixed.normal(3. - 1e-5, 0.5).unwrap();
        assert!(a.distance(b) > 1.);
        assert_eq!(a, original.normal(1e-5, 0.5).unwrap());
        assert_eq!(b, original.normal(3. - 1e-5, 0.5).unwrap());
        let gapped = cornered_tube(1e-3);
        for v in [0., 1.] {
            assert_eq!(gapped.point(0., v), gapped.point(3., v));
        }
        assert!(gapped.point(0., 0.5).distance(gapped.point(3., 0.5)) > 1e-4);
        assert!(periodic_chart(&gapped, 1e-7).is_none());
    }
}
