//! Local transverse sections for an offset curve that folds over its chord.
use super::*;
use openkernel_geom::ChartPoint;

impl Trace {
    pub(in crate::blend::network) fn breaks(&self) -> impl Iterator<Item = f64> + '_ {
        let length = self.sections.last().map_or(1., |c| c.t);
        self.sections.iter().map(move |c| c.t / length)
    }

    fn tangent(&self, body: &Body, point: Vec3, orientation: f64) -> Result<Vec3> {
        let [a, b] = self.fs.map(|f| {
            support(body, f).and_then(|s| need(s.normal_near(point), "section chart normal"))
        });
        let cross = a?.cross(b?);
        if !cross.is_finite() || cross.norm() < 1e-5 {
            return Err("singular section chart tangent".into());
        }
        Ok(need(cross.normalized(), "section tangent")? * orientation)
    }

    pub(super) fn split_sections(
        &mut self,
        body: &Body,
        extent: f64,
        route: Option<f64>,
    ) -> Result<()> {
        let sections = if let Some(orientation) = route {
            self.march_sections(body, extent, orientation, 4096)?
        } else {
            let mut found = None;
            // Without an inherited rail, neither of the two directions is
            // preferred. A bounded connector must identify a unique route.
            for orientation in [-1., 1.] {
                if let Ok(candidate) = self.march_sections(body, extent, orientation, 2048) {
                    if found.is_some() {
                        return Err("ambiguous split section routes".into());
                    }
                    found = Some(candidate);
                }
            }
            need(found, "no bounded split section route")?
        };
        self.points = sections.iter().map(|c| c.point).collect();
        self.sections = sections;
        Ok(())
    }

    fn march_sections(
        &self,
        body: &Body,
        extent: f64,
        orientation: f64,
        budget: usize,
    ) -> Result<Vec<ChartPoint>> {
        let mut remaining = budget;
        let walking_budget = budget / 2;
        let mut correct = |plane, axis, seed| {
            remaining = remaining.checked_sub(1).ok_or("section chart work limit")?;
            self.correct_section(body, plane, axis, orientation, seed)
        };
        let tolerance = 0.01 * body.res_linear();
        let mut points = vec![self.ends[0]];
        let mut walked = 0.;
        let maximum = extent / 128.;
        let mut step = maximum;
        let mut reached = false;
        for _ in 0..walking_budget {
            let point = *points.last().unwrap();
            let tangent = self.tangent(body, point, orientation)?;
            let toward = self.ends[1] - point;
            if toward.dot(tangent) > 0. && toward.norm() <= 2. * step {
                let plane = self.ends[1];
                let seed = point + tangent * toward.dot(tangent);
                if let Ok(end) = correct(plane, tangent, seed) {
                    if end.distance(self.ends[1]) <= tolerance
                        && self.tangent(body, end, orientation)?.dot(tangent) > 0.5
                        && walked + end.distance(point) <= extent
                    {
                        points.push(self.ends[1]);
                        reached = true;
                        break;
                    }
                }
            }
            step = step.min(extent - walked);
            if step <= body.res_linear() {
                return Err("split section extent exhausted".into());
            }
            let plane = point + tangent * step;
            let next = correct(plane, tangent, plane);
            let accepted = next.ok().filter(|&p| {
                p.distance(point) >= step * 0.5
                    && p.distance(point) <= 2. * step
                    && self
                        .tangent(body, p, orientation)
                        .is_ok_and(|t| t.dot(tangent) > 0.5)
            });
            let Some(next) = accepted else {
                step *= 0.5;
                continue;
            };
            walked += point.distance(next);
            if walked > extent {
                return Err("split section extent exhausted".into());
            }
            points.push(next);
            step = (step * 1.5).min(maximum);
        }
        if !reached {
            return Err("section chart work limit".into());
        }
        let tangents = points
            .iter()
            .map(|&p| self.tangent(body, p, orientation))
            .collect::<Result<Vec<_>>>()?;
        let mut sections = Vec::with_capacity(points.len());
        let (mut t, mut scale) = (0., 1.);
        for i in 0..points.len() {
            if i > 0 {
                let before = points[i] - points[i - 1];
                let length = before.norm();
                let cosine = tangents[i].dot(before) / length;
                if cosine <= 0. || tangents[i - 1].dot(before) <= 0. {
                    return Err("reversed local section chart".into());
                }
                t += length * scale;
                if i + 1 < points.len() {
                    let after = points[i + 1] - points[i];
                    let next_cosine = tangents[i].dot(after) / after.norm();
                    if next_cosine <= 0. {
                        return Err("reversed local section chart".into());
                    }
                    // Equal velocity at each join; keep each chart's C1
                    // parameter transition explicit in the strip knot vector.
                    let previous_cosine = tangents[i - 1].dot(before) / length;
                    let turn = tangents[i - 1].dot(tangents[i]);
                    if turn <= 0. || previous_cosine <= 0. {
                        return Err("reversed local section chart".into());
                    }
                    scale *= next_cosine * turn / previous_cosine;
                }
            }
            if !t.is_finite() || !scale.is_finite() || scale <= 0. {
                return Err("invalid section chart scale".into());
            }
            sections.push(ChartPoint {
                point: points[i],
                tangent: tangents[i],
                t,
                scale,
            });
        }
        for pair in sections.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let width = a.point.distance(b.point);
            for fraction in [0.25, 0.5, 0.75] {
                let plane = a.point.lerp(b.point, fraction);
                let forward = correct(plane, a.tangent, a.point)?;
                let reverse = correct(plane, a.tangent, b.point)?;
                if forward.distance(reverse) > tolerance
                    || forward.distance(a.point) > 2. * width
                    || forward.distance(b.point) > 2. * width
                {
                    return Err("ambiguous local section root".into());
                }
            }
        }
        Ok(sections)
    }

    pub(in crate::blend::network) fn direction_at(&self, body: &Body, u: f64) -> Option<Vec3> {
        if self.sections.is_empty() {
            return (self.ends[1] - self.ends[0]).normalized();
        }
        let t = u * self.sections.last()?.t;
        let after = self.sections.partition_point(|c| c.t <= t);
        let i = after.clamp(1, self.sections.len() - 1) - 1;
        let a = self.sections[i];
        let orientation = self
            .tangent(body, a.point, 1.)
            .ok()?
            .dot(a.tangent)
            .signum();
        self.tangent(body, self.chart_at(body, u)?, orientation)
            .ok()
    }

    pub(super) fn chart_at(&self, body: &Body, u: f64) -> Option<Vec3> {
        let t = u * self.sections.last()?.t;
        let after = self.sections.partition_point(|c| c.t <= t);
        let i = after.clamp(1, self.sections.len() - 1) - 1;
        let (a, b) = (self.sections[i], self.sections[i + 1]);
        let fraction = (t - a.t) / (b.t - a.t);
        let seed = a.point.lerp(b.point, fraction);
        let orientation = self
            .tangent(body, a.point, 1.)
            .ok()?
            .dot(a.tangent)
            .signum();
        let point = self
            .correct_section(body, seed, a.tangent, orientation, seed)
            .ok()?;
        let width = a.point.distance(b.point);
        (point.distance(seed) <= width.max(body.res_linear())
            && point.distance(a.point) <= 2. * width.max(body.res_linear())
            && point.distance(b.point) <= 2. * width.max(body.res_linear()))
        .then_some(point)
    }
}

pub(super) fn source_direction(body: &Body, faces: [FaceId; 2], edge: EdgeId) -> Result<f64> {
    let (curve, _) = need(body.edge_curve(edge), "source section rail")?;
    let span = need(body.edge_interval(edge), "source section interval")?;
    let (point, derivative) = curve.point_and_derivative(span.at(0.5));
    let along = need(
        (derivative * (span.end - span.start)).normalized(),
        "source section direction",
    )?;
    let normals = faces.map(|f| {
        support(body, f).and_then(|s| need(s.normal_near(point), "source section normal"))
    });
    let [a, b] = normals;
    let det = a?.cross(b?).dot(along);
    if !det.is_finite() || det.abs() < 1e-5 {
        return Err("singular inherited section direction".into());
    }
    Ok(det.signum())
}
