//! Reads the S-curve plates of `tests/workflows/s_curve_cases.txt`, and the
//! thin walls of `strip_cases.txt`.
use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{Profile, ProfileCurve, ProfileSide};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// A closed outline in the plane z = 0, anticlockwise.
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    pub sides: Vec<ProfileCurve>,
}

/// One case: an outline, what is done to it and what must come out.
#[derive(Clone, Debug, Default)]
pub struct Case {
    pub id: String,
    /// `sketch`: round the outline's corners. `solid`: round the uprights.
    pub route: String,
    pub radius: f64,
    /// The sides that start at a corner.
    pub corners: Vec<usize>,
    pub height: f64,
    /// `none`, `top`, `both` or `chain`: which edges of the solid to round.
    pub rim: String,
    pub rim_radius: f64,
    pub chain: Vec<usize>,
    /// The edges of a thin wall to round: whether at the top, and the sides.
    pub picks: Vec<(bool, Vec<usize>)>,
    /// Volume, area and the least number of faces; none if it must refuse.
    pub exact: Option<(f64, f64, usize)>,
    pub outline: Drawn,
    /// The outline with its rounds drawn in by hand.
    pub rounded: Option<Drawn>,
}

fn end_of(side: &ProfileCurve) -> Point3 {
    match side {
        ProfileCurve::Side(ProfileSide::Line { to } | ProfileSide::Arc { to, .. }) => *to,
        ProfileCurve::Spline(s) => s.point(s.domain().high),
    }
}

impl Drawn {
    pub fn start(&self) -> Point3 {
        self.sides.last().map_or(Vec3::ZERO, end_of)
    }

    pub fn profile(&self) -> Result<Profile> {
        Ok(Profile::with_curves(self.start(), Vec3::Z, &self.sides)?)
    }

    /// A point half way along a side.
    pub fn middle(&self, side: usize) -> Point3 {
        let before = side
            .checked_sub(1)
            .map_or(self.start(), |i| end_of(&self.sides[i]));
        match &self.sides[side] {
            ProfileCurve::Spline(s) => s.point(0.5 * (s.domain().low + s.domain().high)),
            other => before.lerp(end_of(other), 0.5),
        }
    }

    /// The corner a side starts from.
    pub fn corner(&self, side: usize) -> Point3 {
        side.checked_sub(1)
            .map_or(self.start(), |i| end_of(&self.sides[i]))
    }
}

fn side(line: &str) -> Result<ProfileCurve> {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap_or("");
    let rest: Vec<&str> = words.collect();
    let numbers = |w: &[&str]| {
        w.iter()
            .map(|x| x.parse::<f64>())
            .collect::<std::result::Result<Vec<_>, _>>()
    };
    Ok(match kind {
        "line" => {
            let n = numbers(&rest)?;
            ProfileSide::Line {
                to: Vec3::new(n[0], n[1], 0.0),
            }
            .into()
        }
        "arc" => {
            let n = numbers(&rest[..4])?;
            ProfileSide::Arc {
                to: Vec3::new(n[0], n[1], 0.0),
                centre: Vec3::new(n[2], n[3], 0.0),
                anticlockwise: rest[4] == "left",
            }
            .into()
        }
        "spline" => {
            let (degree, count): (usize, usize) = (rest[0].parse()?, rest[1].parse()?);
            let n = numbers(&rest[2..])?;
            let (knots, points) = n.split_at(count + degree + 1);
            let points = points
                .chunks(2)
                .map(|p| Vec3::new(p[0], p[1], 0.0))
                .collect();
            NurbsCurve::new(degree, KnotVector::new(knots.to_vec())?, points, None)?.into()
        }
        _ => return Err(format!("not a side: {line}").into()),
    })
}

/// Every case in the file.
pub fn read(text: &str) -> Result<Vec<Case>> {
    let (mut cases, mut case, mut hand) = (Vec::new(), Case::default(), false);
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[0] {
            "case" => {
                (case, hand) = (
                    Case {
                        id: words[1].into(),
                        ..Case::default()
                    },
                    false,
                )
            }
            "route" => case.route = words[1].into(),
            "round" => {
                case.radius = words[1].parse()?;
                case.corners = words[2..]
                    .iter()
                    .map(|w| w.parse())
                    .collect::<std::result::Result<_, _>>()?;
            }
            "height" => case.height = words[1].parse()?,
            "rim" => {
                (case.rim, case.rim_radius) = (words[1].into(), words[2].parse()?);
                case.chain = words[3..]
                    .iter()
                    .map(|w| w.parse())
                    .collect::<std::result::Result<_, _>>()?;
            }
            "fillet" => case.rim_radius = words[1].parse()?,
            "pick" => {
                let sides = words[2..].iter().map(|w| w.parse());
                let sides = sides.collect::<std::result::Result<_, _>>()?;
                case.picks.push((words[1] == "top", sides));
            }
            "exact" => case.exact = Some((words[1].parse()?, words[2].parse()?, words[3].parse()?)),
            "refuse" => case.exact = None,
            "outline" => hand = false,
            "rounded" => (case.rounded, hand) = (Some(Drawn::default()), true),
            "end" => cases.push(std::mem::take(&mut case)),
            _ => match (&mut case.rounded, hand) {
                (Some(drawn), true) => drawn.sides.push(side(line)?),
                _ => case.outline.sides.push(side(line)?),
            },
        }
    }
    Ok(cases)
}
