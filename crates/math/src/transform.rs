use crate::{Point3, Vec3};

/// A similarity transformation of 3-space: a rotation or a rotation with a
/// reflection, then a uniform scale, then a translation.
///
/// `p ↦ scale · Q p + translation`, with `Q` orthogonal. These are the
/// transformations under which every analytic curve and surface keeps its
/// type, and they are what the `TRANSFORM` node of the XT format holds when
/// its perspective and non-uniform parts are unused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// The rows of the orthogonal matrix `Q`.
    rows: [Vec3; 3],
    scale: f64,
    translation: Vec3,
    reflects: bool,
}

impl Transform {
    /// The transformation that moves nothing.
    pub const IDENTITY: Transform = Transform {
        rows: [Vec3::X, Vec3::Y, Vec3::Z],
        scale: 1.0,
        translation: Vec3::ZERO,
        reflects: false,
    };

    /// A translation by `offset`.
    pub fn translation(offset: Vec3) -> Transform {
        Transform {
            translation: offset,
            ..Transform::IDENTITY
        }
    }

    /// A rotation by `angle` radians about the line through `point` along
    /// `axis`, anticlockwise seen looking back down the axis.
    ///
    /// Returns `None` if `axis` has no direction.
    pub fn rotation(point: Point3, axis: Vec3, angle: f64) -> Option<Transform> {
        let k = axis.normalized()?;
        let (sin, cos) = angle.sin_cos();
        // Rodrigues' formula: Q = cos I + sin [k]× + (1 − cos) k kᵀ.
        let row =
            |e: Vec3, cross_row: Vec3, ke: f64| e * cos + cross_row * sin + k * ((1.0 - cos) * ke);
        let rows = [
            row(Vec3::X, Vec3::new(0.0, -k.z, k.y), k.x),
            row(Vec3::Y, Vec3::new(k.z, 0.0, -k.x), k.y),
            row(Vec3::Z, Vec3::new(-k.y, k.x, 0.0), k.z),
        ];
        Some(Transform::about(point, rows, 1.0, false))
    }

    /// A uniform scale by `factor` that keeps `centre` fixed.
    ///
    /// Returns `None` unless `factor` is positive and finite.
    pub fn scaling(centre: Point3, factor: f64) -> Option<Transform> {
        (factor > 0.0 && factor.is_finite())
            .then(|| Transform::about(centre, Transform::IDENTITY.rows, factor, false))
    }

    /// A reflection in the plane through `point` with the given `normal`.
    ///
    /// Returns `None` if `normal` has no direction.
    pub fn reflection(point: Point3, normal: Vec3) -> Option<Transform> {
        let n = normal.normalized()?;
        let rows = [
            Vec3::X - n * (2.0 * n.x),
            Vec3::Y - n * (2.0 * n.y),
            Vec3::Z - n * (2.0 * n.z),
        ];
        Some(Transform::about(point, rows, 1.0, true))
    }

    /// The transformation `p ↦ scale · Q p + translation` from the rows of
    /// `Q`, as an exchange file holds them.
    ///
    /// Returns `None` unless the rows are orthonormal to within `1e-9`,
    /// and `scale` is positive and finite. The rows are made exactly
    /// orthonormal, keeping the first row's direction.
    pub fn from_parts(rows: [Vec3; 3], scale: f64, translation: Vec3) -> Option<Transform> {
        const SLACK: f64 = 1e-9;
        let finite = |v: Vec3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        if !(rows.iter().all(|&r| finite(r)) && finite(translation)) {
            return None;
        }
        if !(scale > 0.0 && scale.is_finite()) {
            return None;
        }
        for i in 0..3 {
            for j in i..3 {
                let expected = if i == j { 1.0 } else { 0.0 };
                if (rows[i].dot(rows[j]) - expected).abs() > SLACK {
                    return None;
                }
            }
        }
        let reflects = rows[0].cross(rows[1]).dot(rows[2]) < 0.0;
        // Gram–Schmidt, then the third row from the first two.
        let a = rows[0].normalized()?;
        let b = (rows[1] - a * a.dot(rows[1])).normalized()?;
        let c = if reflects { b.cross(a) } else { a.cross(b) };
        Some(Transform {
            rows: [a, b, c],
            scale,
            translation,
            reflects,
        })
    }

    /// The linear map `scale · Q` applied about a fixed point.
    fn about(fixed: Point3, rows: [Vec3; 3], scale: f64, reflects: bool) -> Transform {
        let mut t = Transform {
            rows,
            scale,
            translation: Vec3::ZERO,
            reflects,
        };
        t.translation = fixed - t.vector(fixed);
        t
    }

    /// The transformation that applies `self` and then `next`.
    pub fn then(&self, next: &Transform) -> Transform {
        let columns = self.columns();
        let rows = next.rows.map(|row| {
            Vec3::new(
                row.dot(columns[0]),
                row.dot(columns[1]),
                row.dot(columns[2]),
            )
        });
        Transform {
            rows,
            scale: self.scale * next.scale,
            translation: next.point(self.translation),
            reflects: self.reflects != next.reflects,
        }
    }

    /// The transformation that undoes this one.
    pub fn inverse(&self) -> Transform {
        let rows = self.columns();
        let scale = 1.0 / self.scale;
        let moved = Vec3::new(
            rows[0].dot(self.translation),
            rows[1].dot(self.translation),
            rows[2].dot(self.translation),
        );
        Transform {
            rows,
            scale,
            translation: moved * -scale,
            reflects: self.reflects,
        }
    }

    fn columns(&self) -> [Vec3; 3] {
        let [a, b, c] = self.rows;
        [
            Vec3::new(a.x, b.x, c.x),
            Vec3::new(a.y, b.y, c.y),
            Vec3::new(a.z, b.z, c.z),
        ]
    }

    /// The image of a point.
    pub fn point(&self, p: Point3) -> Point3 {
        self.vector(p) + self.translation
    }

    /// The image of a displacement: rotated or reflected, and scaled.
    pub fn vector(&self, v: Vec3) -> Vec3 {
        self.direction(v) * self.scale
    }

    /// The image of a direction: rotated or reflected, and not scaled, so a
    /// unit vector stays a unit vector.
    pub fn direction(&self, v: Vec3) -> Vec3 {
        Vec3::new(
            self.rows[0].dot(v),
            self.rows[1].dot(v),
            self.rows[2].dot(v),
        )
    }

    /// The images of a unit axis and a unit vector perpendicular to it,
    /// made exactly unit and perpendicular again so that rounding does not
    /// build up over repeated transformations.
    pub fn axes(&self, z: Vec3, x: Vec3) -> (Vec3, Vec3) {
        let z = self.direction(z);
        let z = z.normalized().unwrap_or(z);
        let x = self.direction(x);
        let x = x - z * x.dot(z);
        (z, x.normalized().unwrap_or(x))
    }

    /// The image of a length.
    pub fn length(&self, length: f64) -> f64 {
        length * self.scale
    }

    /// The uniform scale factor, which is positive.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Whether the transformation turns right-handed frames into left-handed ones.
    pub fn is_reflection(&self) -> bool {
        self.reflects
    }

    /// `1` for a transformation that keeps handedness and `-1` for one that reverses it.
    pub fn handedness(&self) -> f64 {
        if self.reflects {
            -1.0
        } else {
            1.0
        }
    }

    /// The rows of the orthogonal matrix, without the scale.
    pub fn rotation_rows(&self) -> [Vec3; 3] {
        self.rows
    }

    /// The translation applied after the rotation and scale.
    pub fn offset(&self) -> Vec3 {
        self.translation
    }
}

impl Default for Transform {
    fn default() -> Transform {
        Transform::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-14
    }

    #[test]
    fn rotation_turns_anticlockwise_about_its_axis_and_fixes_it() {
        let t = Transform::rotation(Vec3::new(1.0, 0.0, 0.0), Vec3::Z * 3.0, FRAC_PI_2).unwrap();
        assert!(close(
            t.point(Vec3::new(2.0, 0.0, 5.0)),
            Vec3::new(1.0, 1.0, 5.0)
        ));
        assert!(close(
            t.point(Vec3::new(1.0, 0.0, -7.0)),
            Vec3::new(1.0, 0.0, -7.0)
        ));
        assert!(close(t.direction(Vec3::X), Vec3::Y));
        assert!(!t.is_reflection());
        assert!(Transform::rotation(Vec3::ZERO, Vec3::ZERO, 1.0).is_none());
    }

    #[test]
    fn scaling_keeps_its_centre_and_reflection_keeps_its_plane() {
        let centre = Vec3::new(1.0, 2.0, 3.0);
        let s = Transform::scaling(centre, 2.0).unwrap();
        assert!(close(s.point(centre), centre));
        assert!(close(s.point(centre + Vec3::X), centre + Vec3::X * 2.0));
        assert!(close(s.direction(Vec3::X), Vec3::X));
        assert_eq!(s.length(3.0), 6.0);
        assert!(Transform::scaling(centre, 0.0).is_none());
        assert!(Transform::scaling(centre, -1.0).is_none());

        let r = Transform::reflection(centre, Vec3::Z).unwrap();
        assert!(close(r.point(centre + Vec3::X), centre + Vec3::X));
        assert!(close(r.point(centre + Vec3::Z), centre - Vec3::Z));
        assert!(r.is_reflection());
        assert_eq!(r.handedness(), -1.0);
    }

    #[test]
    fn then_composes_and_inverse_undoes() {
        let a =
            Transform::rotation(Vec3::new(0.3, -1.0, 2.0), Vec3::new(1.0, 2.0, -0.5), 0.7).unwrap();
        let b = Transform::scaling(Vec3::new(-1.0, 0.5, 0.0), 1.75).unwrap();
        let c = Transform::reflection(Vec3::new(0.1, 0.2, 0.3), Vec3::new(1.0, 1.0, 0.0)).unwrap();
        let d = Transform::translation(Vec3::new(4.0, -5.0, 6.0));
        let all = a.then(&b).then(&c).then(&d);
        let p = Vec3::new(0.25, 1.5, -2.0);
        assert!(close(all.point(p), d.point(c.point(b.point(a.point(p))))));
        assert!(all.is_reflection());
        assert!((all.scale() - 1.75).abs() < 1e-15);
        assert!(close(all.inverse().point(all.point(p)), p));
        assert!(close(all.then(&all.inverse()).point(p), p));
        // Cross products pick up the handedness.
        let (u, v) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(-2.0, 0.5, 1.0));
        assert!(close(
            all.direction(u).cross(all.direction(v)),
            all.direction(u.cross(v)) * all.handedness()
        ));
    }

    #[test]
    fn axes_stay_orthonormal() {
        let t = Transform::rotation(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0), 0.1).unwrap();
        let (mut z, mut x) = (Vec3::Z, Vec3::X);
        for _ in 0..1000 {
            (z, x) = t.axes(z, x);
        }
        assert!(z.is_unit(1e-15) && x.is_unit(1e-15) && z.dot(x).abs() < 1e-15);
    }

    #[test]
    fn parts_round_trip_and_bad_parts_are_refused() {
        let spin = Transform::rotation(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, -2.0, 0.5), 0.7)
            .unwrap()
            .then(&Transform::reflection(Vec3::X, Vec3::new(0.0, 1.0, 1.0)).unwrap())
            .then(&Transform::scaling(Vec3::Y, 2.5).unwrap());
        let again =
            Transform::from_parts(spin.rotation_rows(), spin.scale(), spin.offset()).unwrap();
        assert!(again.is_reflection());
        let p = Vec3::new(0.3, -1.2, 4.0);
        assert!(again.point(p).distance(spin.point(p)) < 1e-14);
        let rows = Transform::IDENTITY.rotation_rows();
        assert!(Transform::from_parts(rows, 0.0, Vec3::ZERO).is_none());
        assert!(Transform::from_parts(rows, f64::NAN, Vec3::ZERO).is_none());
        let sheared = [Vec3::X, Vec3::new(0.1, 1.0, 0.0), Vec3::Z];
        assert!(Transform::from_parts(sheared, 1.0, Vec3::ZERO).is_none());
        let stretched = [Vec3::X * 2.0, Vec3::Y, Vec3::Z];
        assert!(Transform::from_parts(stretched, 1.0, Vec3::ZERO).is_none());
    }
}
