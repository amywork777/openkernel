use crate::Vec3;

/// A closed interval of the real line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

impl Interval {
    pub const fn new(low: f64, high: f64) -> Interval {
        Interval { low, high }
    }

    pub fn length(self) -> f64 {
        self.high - self.low
    }

    pub fn contains(self, t: f64, tolerance: f64) -> bool {
        t >= self.low - tolerance && t <= self.high + tolerance
    }

    pub fn clamp(self, t: f64) -> f64 {
        t.clamp(self.low, self.high)
    }

    /// The value a fraction `s` of the way from `low` to `high`.
    pub fn at(self, s: f64) -> f64 {
        self.low + s * (self.high - self.low)
    }
}

/// An axis-aligned box in 3-space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// The smallest box containing all of `points`, or `None` if there are none.
    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Option<Aabb> {
        let mut points = points.into_iter();
        let first = points.next()?;
        Some(points.fold(
            Aabb {
                min: first,
                max: first,
            },
            Aabb::including,
        ))
    }

    /// This box grown to contain `p`.
    pub fn including(self, p: Vec3) -> Aabb {
        Aabb {
            min: Vec3::new(
                self.min.x.min(p.x),
                self.min.y.min(p.y),
                self.min.z.min(p.z),
            ),
            max: Vec3::new(
                self.max.x.max(p.x),
                self.max.y.max(p.y),
                self.max.z.max(p.z),
            ),
        }
    }

    pub fn contains(self, p: Vec3, tolerance: f64) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] - tolerance && p[i] <= self.max[i] + tolerance)
    }

    /// The cube of edge length `size` centred on the origin.
    pub fn size_box(size: f64) -> Aabb {
        let h = 0.5 * size;
        Aabb {
            min: Vec3::new(-h, -h, -h),
            max: Vec3::new(h, h, h),
        }
    }
}
