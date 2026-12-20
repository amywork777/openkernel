//! Sufficient, deliberately conservative independence of rolling supports.
//! Entire support enclosures are used, never sampled contacts or Trace points.
//! This is an eligibility certificate only; all local continuation guards run.
use super::*;

struct Bounds {
    low: [f64; 3],
    high: [f64; 3],
}

fn coordinates(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

impl Bounds {
    fn points(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for p in points {
            if !p.is_finite() {
                return None;
            }
            for (i, x) in coordinates(p).into_iter().enumerate() {
                low[i] = low[i].min(x);
                high[i] = high[i].max(x);
            }
        }
        low.iter()
            .chain(&high)
            .all(|x| x.is_finite())
            .then_some(Self { low, high })
    }

    fn support(surface: &Surface) -> Option<Self> {
        match surface {
            Surface::Nurbs(patch) => {
                // Positive rational basis functions sum to one throughout the
                // finite surface domain, so the full control hull encloses it.
                // Do not substitute vertices, trim samples or corner contacts.
                if patch
                    .weights()
                    .is_some_and(|ws| ws.iter().any(|w| !w.is_finite() || *w <= 0.))
                {
                    return None;
                }
                Self::points(patch.points().iter().copied())
            }
            Surface::Torus(t) => {
                // A whole-torus sphere is looser than its oriented box but
                // includes every sheet and every periodic seam.
                let extent = t.major_radius.abs() + t.minor_radius.abs();
                if !extent.is_finite() || extent <= 0. {
                    return None;
                }
                let delta = Vec3::new(extent, extent, extent);
                Self::points([t.centre - delta, t.centre + delta])
            }
            _ => None,
        }
    }

    fn separated(&self, other: &Self, reach: f64) -> bool {
        // Strict separation of inflated boxes proves that no radius ball
        // (including contact residual slack) can touch both finite supports.
        // Coordinate-scale roundoff is charged against the gap, never used
        // to turn contact or an uncertain comparison into independence.
        (0..3).any(|i| {
            let scale = self.low[i]
                .abs()
                .max(self.high[i].abs())
                .max(other.low[i].abs())
                .max(other.high[i].abs())
                .max(reach);
            let gap = (other.low[i] - self.high[i]).max(self.low[i] - other.high[i]);
            let required = 2. * reach + 128. * f64::EPSILON * scale;
            gap.is_finite() && required.is_finite() && gap > required
        })
    }
}

pub(super) fn certify(body: &Body, carriers: &[FaceId], radius: f64) -> Result<()> {
    let reach = radius + body.res_linear();
    if !radius.is_finite() || radius <= 0. || !reach.is_finite() {
        return Err(Failure::Overflow);
    }
    let bounds = carriers
        .iter()
        .map(|&face| {
            Bounds::support(support(body, face)?)
                .ok_or_else(|| Failure::from("rolling support lacks finite enclosure"))
        })
        .collect::<Result<Vec<_>>>()?;
    for (i, a) in bounds.iter().enumerate() {
        if bounds[i + 1..].iter().any(|b| !a.separated(b, reach)) {
            return Err("coupled rolling supports require continuation".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};

    fn patch(offset: Vec3, weights: Option<Vec<f64>>) -> Surface {
        let direction = NurbsDirection {
            degree: 1,
            knots: KnotVector::new(vec![0., 0., 1., 1.]).unwrap(),
            count: 2,
        };
        NurbsSurface::new(
            direction.clone(),
            direction,
            vec![
                offset,
                offset + Vec3::Y,
                offset + Vec3::X,
                offset + Vec3::X + Vec3::Y,
            ],
            weights,
        )
        .unwrap()
        .into()
    }

    #[test]
    fn entire_positive_rational_hulls_separate_at_any_scale() {
        for scale in [0.001, 1., 1000.] {
            for offset in [Vec3::ZERO, Vec3::new(1e6, -1e6, 1e6)] {
                let a = Bounds::support(&patch(offset, Some(vec![0.01, 10., 1., 2.]))).unwrap();
                let b = Bounds::support(&patch(offset + Vec3::Z * (3. * scale), None)).unwrap();
                assert!(a.separated(&b, scale));
                assert!(b.separated(&a, scale));
            }
        }
    }

    #[test]
    fn projected_and_outside_parameters_stay_in_the_finite_hull() {
        let Surface::Nurbs(patch) = patch(Vec3::ZERO, Some(vec![0.01, 10., 1., 2.])) else {
            unreachable!()
        };
        // The certificate relies on finite evaluation, not the tangent plane
        // implicitly suggested by a clamped boundary normal.
        for (u, v) in [(-1e6, 1e6), (1e6, -1e6), (0.5, 0.5)] {
            let p = patch.point(u, v);
            assert!((-1e-12..=1. + 1e-12).contains(&p.x));
            assert!((-1e-12..=1. + 1e-12).contains(&p.y));
            assert!(p.z.abs() < 1e-12);
        }
        for p in [Vec3::new(-100., 100., 5.), Vec3::new(100., -100., -5.)] {
            let (u, v) = patch.parameters_of(p);
            assert!((0. ..=1.).contains(&u));
            assert!((0. ..=1.).contains(&v));
            assert!(patch.point(u, v).is_finite());
        }
    }

    #[test]
    fn touching_overlapping_and_uncertain_enclosures_reject() {
        let a = Bounds::support(&patch(Vec3::ZERO, None)).unwrap();
        for z in [0., 1., 2., 2. + f64::EPSILON] {
            let b = Bounds::support(&patch(Vec3::Z * z, None)).unwrap();
            assert!(!a.separated(&b, 1.));
        }
        assert!(!a.separated(&a, 0.001));
        assert!(!a.separated(&a, f64::INFINITY));
        assert!(Bounds::points([]).is_none());
        assert!(Bounds::points([Vec3::new(f64::NAN, 0., 0.)]).is_none());
    }

    #[test]
    fn enclosure_uses_interior_controls_not_only_corners() {
        let direction = NurbsDirection {
            degree: 2,
            knots: KnotVector::new(vec![0., 0., 0., 1., 1., 1.]).unwrap(),
            count: 3,
        };
        let mut points = vec![Vec3::ZERO; 9];
        points[4] = Vec3::Z * 100.;
        let surface = NurbsSurface::new(direction.clone(), direction, points, None).unwrap();
        let a = Bounds::support(&surface.into()).unwrap();
        let b = Bounds::support(&patch(Vec3::Z * 50., None)).unwrap();
        assert!(!a.separated(&b, 1.));
    }
    fn body_with(surfaces: Vec<(Surface, Sense)>) -> (Body, Vec<FaceId>) {
        use openkernel_topo::BodyKind;
        let mut body = Body::new(BodyKind::Solid);
        let front = body.add_shell(body.exterior());
        let region = body.add_region(true);
        let back = body.add_shell(region);
        let faces = surfaces
            .into_iter()
            .map(|(surface, sense)| {
                let id = body.add_surface(surface, Sense::Positive);
                body.add_face(Some(id), sense, front, back)
            })
            .collect();
        (body, faces)
    }

    #[test]
    fn body_certificate_checks_nonadjacent_pairs_and_duplicates() {
        let (body, faces) = body_with(
            [0., 10., 0.5]
                .map(|z| (patch(Vec3::Z * z, None), Sense::Positive))
                .to_vec(),
        );
        assert!(certify(&body, &faces[..2], 1.).is_ok());
        assert!(certify(&body, &faces[1..], 1.).is_ok());
        assert!(certify(&body, &faces, 1.).is_err());
        assert!(certify(&body, &[faces[0], faces[0]], 1.).is_err());
        for radius in [0., -1., f64::NAN, f64::INFINITY] {
            assert!(certify(&body, &faces[..2], radius).is_err());
        }
    }

    fn torus(z: f64) -> Surface {
        openkernel_geom::Torus::new(Vec3::Z * z, Vec3::Z, 5., 1., Vec3::X)
            .unwrap()
            .into()
    }

    #[test]
    fn body_certificate_encloses_whole_torus_and_mixed_supports() {
        let (body, faces) = body_with(vec![
            (torus(0.), Sense::Negative),
            (torus(15.), Sense::Negative),
            (patch(Vec3::Z * 30., None), Sense::Positive),
        ]);
        assert!(certify(&body, &faces, 1.).is_ok());
        let (body, faces) = body_with(vec![
            (torus(0.), Sense::Negative),
            (patch(Vec3::Z * 7., None), Sense::Positive),
        ]);
        assert!(certify(&body, &faces, 1.).is_err());
    }

    #[test]
    fn dispatch_preserves_provenance_and_selection_guards() {
        for separated in [false, true] {
            let (mut body, faces) = body_with(vec![
                (patch(Vec3::ZERO, None), Sense::Positive),
                (
                    patch(Vec3::Z * if separated { 10. } else { 1. }, None),
                    Sense::Positive,
                ),
            ]);
            // A sentinel vertex forces the existing complete-selection guard
            // after eligibility, without fabricating a valid rounded solid.
            let point = body.add_point(Vec3::ZERO);
            body.add_vertex(point);
            let chosen = BTreeSet::new();
            assert!(matches!(
                super::super::round(&body, &chosen, 1., &BTreeSet::new()),
                Err(Failure::Unsupported(
                    "unsupported local offset configuration"
                ))
            ));
            let generated = faces.into_iter().collect();
            let result = super::super::round(&body, &chosen, 1., &generated);
            if separated {
                assert!(matches!(
                    result,
                    Err(Failure::Unsupported(
                        "complete centre fan selection required"
                    ))
                ));
            } else {
                assert!(matches!(
                    result,
                    Err(Failure::Unsupported(
                        "coupled rolling supports require continuation"
                    ))
                ));
            }
        }
    }
}
