//! Partial turns from a radial cut, checked against a meridian area
//! and the first two moments of the section radius.
use openkernel_corpus::{mesh::measure_closed, turned};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    extrude, intersect, mass_properties, sphere, subtract, tessellate, torus, FacetOptions, Profile,
};
use openkernel_topo::{check, compare, Body};
use std::f64::consts::PI;

struct Meridian {
    whole: Body,
    volume: f64,
    area: f64,
    section: f64,
    // Ratio of the second and first radial moments of area.
    radial: f64,
    height: f64,
}

fn ray(angle: f64) -> Vec3 {
    Vec3::new(angle.cos(), angle.sin(), 0.)
}

impl Meridian {
    fn verify(&self, b: &Body, angle: f64, mid: f64, cut: bool) {
        let f = angle / (2. * PI);
        let volume = f * self.volume;
        let area = f * self.area + 2. * self.section;
        let centre =
            ray(mid) * (self.radial * (angle / 2.).sin() / (angle / 2.)) + Vec3::Z * self.height;
        assert!(check(b).is_empty());
        let file = openkernel_xt::write_text(&[b], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(b, &copy).unwrap();
        let step = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
        if cut
            && self.whole.surfaces().any(|id| {
                matches!(
                    self.whole.surface(id).def.as_basic(),
                    Some(openkernel_geom::Surface::Cone(_))
                )
            })
        {
            // A plane through the axis meets a cone in two of its straight
            // generators, exactly: nothing is left to write as the meeting
            // of two surfaces.
            assert_eq!(step.matches("=INTERSECTION_CURVE(").count(), 0);
        }
        let restored = openkernel_step::read_text(&step).unwrap();
        assert_eq!(restored.len(), 1);
        let meridian_rings = cut
            && self.whole.surfaces().any(|id| {
                matches!(
                    self.whole.surface(id).def.as_basic(),
                    Some(openkernel_geom::Surface::Torus(_))
                )
            });
        for part in [b, &copy, &restored[0]] {
            if meridian_rings {
                // Both radial cuts must be complete meridian circles.
                let rings: Vec<_> = part.edges().collect();
                assert_eq!(rings.len(), 2);
                for e in rings {
                    assert!(part.edge_ends(e).is_none());
                    let curve = part.edge_curve(e).unwrap().0;
                    let interval = part.edge_interval(e).unwrap();
                    for i in 0..16 {
                        let p = curve.point(interval.at(i as f64 / 16.));
                        let r = p.x.hypot(p.y);
                        assert!(((r - 3.).hypot(p.z) - 1.).abs() < 1e-8);
                        assert!([-1., 1.].iter().any(|&sign| {
                            let d = ray(mid + sign * angle / 2.);
                            ((p - Vec3::Z * p.z) - d * r).norm() < 1e-8
                        }));
                    }
                }
            }
            let m = mass_properties(part).unwrap();
            assert!((m.volume - volume).abs() < 1e-7, "{m:?} expected {volume}");
            assert!((m.area - area).abs() < 1e-7, "{m:?} expected {area}");
            assert!(
                m.centre.distance(centre) < 1e-7,
                "{m:?} expected {centre:?}"
            );
        }
        let mesh = tessellate(&restored[0], &FacetOptions::new(0.005, 0.15)).unwrap();
        let triangles: Vec<_> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| i as usize))
            .collect();
        let m = measure_closed(&mesh.points, &triangles).unwrap();
        assert_eq!(m.euler, 2);
        assert!((m.area / area - 1.).abs() < 0.01);
        // Sum signed tetrahedra with the origin as the fourth vertex.
        let moment = triangles.iter().fold(Vec3::ZERO, |sum, t| {
            let [a, b, c] = t.map(|i| mesh.points[i]);
            sum + (a + b + c) * (a.dot(b.cross(c)) / 24.)
        });
        assert!((moment / m.signed_volume).distance(centre) < 0.01);
        assert!((m.signed_volume / volume - 1.).abs() < 0.01, "{m:?}");
    }

    fn turn(&self, profile: Profile) {
        for angle in [PI / 2., -4. * PI / 3.] {
            for axis in [Vec3::Z, -Vec3::Z] {
                let b = openkernel_model::revolve_through(&profile, Vec3::Z * 0.25, axis, angle)
                    .unwrap();
                self.verify(&b, angle.abs(), 0.3 + axis.z * angle / 2., false);
            }
        }
    }

    fn cut(&self) {
        for angle in [PI / 2., 2. * PI / 3.] {
            let mid = 0.3;
            let origin = Vec3::Z * (-8.);
            let profile = Profile::polygon(
                Vec3::Z,
                &[
                    origin,
                    origin + ray(mid - angle / 2.) * 16.,
                    origin + ray(mid + angle / 2.) * 16.,
                ],
            )
            .unwrap();
            let tool = extrude(&profile, Vec3::Z * 16.).unwrap();
            self.verify(&intersect(&self.whole, &tool).unwrap(), angle, mid, true);
            self.verify(
                &subtract(&self.whole, &tool).unwrap(),
                2. * PI - angle,
                mid + PI,
                true,
            );
        }
    }
}

fn xz(radius: f64, height: f64) -> Vec3 {
    ray(0.3) * radius + Vec3::Z * height
}
fn normal() -> Vec3 {
    ray(0.3).cross(Vec3::Z)
}

#[test]
fn collar() {
    let t = turned::tube();
    let section = Meridian {
        whole: t.body,
        volume: 20. * PI,
        area: 50. * PI,
        section: 4.,
        radial: 38. / 15.,
        height: 2.,
    };
    section.cut();
    section.turn(
        Profile::polygon(normal(), &[xz(2., 0.), xz(3., 0.), xz(3., 4.), xz(2., 4.)]).unwrap(),
    );
}
#[test]
fn circular_meridian() {
    let section = Meridian {
        whole: torus(&Frame::world(), 3., 1.).unwrap(),
        volume: 6. * PI * PI,
        area: 12. * PI * PI,
        section: PI,
        radial: 37. / 12.,
        height: 0.,
    };
    section.cut();
    let arc = |radius| openkernel_model::ProfileSide::Arc {
        to: xz(radius, 0.),
        centre: xz(3., 0.),
        anticlockwise: true,
    };
    section.turn(Profile::new(xz(4., 0.), normal(), &[arc(2.), arc(4.)]).unwrap());
}
#[test]
fn semicircle_meeting_axis() {
    let section = Meridian {
        whole: sphere(&Frame::world(), 2.).unwrap(),
        volume: 32. * PI / 3.,
        area: 16. * PI,
        section: 2. * PI,
        radial: 3. * PI / 8.,
        height: 0.,
    };
    section.cut();
    use openkernel_model::ProfileSide::{Arc, Line};
    section.turn(
        Profile::new(
            xz(0., -2.),
            normal(),
            &[
                Arc {
                    to: xz(0., 2.),
                    centre: Vec3::ZERO,
                    anticlockwise: true,
                },
                Line { to: xz(0., -2.) },
            ],
        )
        .unwrap(),
    );
}

#[test]
fn generators_of_a_frustum() {
    for inverted in [false, true] {
        let (a, b) = if inverted { (1., 3.) } else { (3., 1.) };
        let section = Meridian {
            whole: openkernel_model::cone(&Frame::world(), a, b, 4.).unwrap(),
            volume: 52. * PI / 3.,
            area: (10. + 8. * 5f64.sqrt()) * PI,
            section: 8.,
            radial: 20. / 13.,
            height: if inverted { 34. / 13. } else { 18. / 13. },
        };
        section.cut();
        section.turn(
            Profile::polygon(normal(), &[xz(0., 0.), xz(a, 0.), xz(b, 4.), xz(0., 4.)]).unwrap(),
        );
    }
}
