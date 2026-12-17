//! A pole-to-pole chart seam makes the retained apple-torus domain explicit.
use super::{flag, Circle, Curve, File, Result, Surface, Vec3};
use openkernel_geom::{NurbsCurve, Torus};
impl File {
    pub(super) fn torus_poles(&mut self, t: &Torus, sid: usize, inner: bool) -> Result<usize> {
        let range = t.v_range().interval;
        let z = ((t.minor_radius - t.major_radius) * (t.minor_radius + t.major_radius)).sqrt();
        let a = self.vertex(t.centre - t.axis * z);
        let b = self.vertex(t.centre + t.axis * z);
        let curve = Circle::new(
            t.centre + t.x_axis * t.major_radius,
            t.x_axis.cross(t.axis),
            t.x_axis,
            t.minor_radius,
        )
        .map_err(|e| super::Error::Unsupported(e.to_string()))?;
        let master = self.curve(&Curve::Circle(curve))?;
        let mut pc = Vec::new();
        for u in [0., std::f64::consts::TAU] {
            let uv = NurbsCurve::segment(Vec3::new(u, range.low, 0.), Vec3::new(u, range.high, 0.))
                .map_err(|e| super::Error::Unsupported(e.to_string()))?;
            pc.push(self.parameter_curve(sid, &uv, &Surface::Torus(*t)));
        }
        let seam = self.add(format!(
            "SEAM_CURVE('',#{master},(#{},#{}),.CURVE_3D.)",
            pc[0], pc[1]
        ));
        let edge = self.add(format!("EDGE_CURVE('',#{a},#{b},#{seam},.T.)"));
        let down = self.add(format!("ORIENTED_EDGE('',*,*,#{edge},.F.)"));
        let up = self.add(format!("ORIENTED_EDGE('',*,*,#{edge},.T.)"));
        let lp = self.add(format!("EDGE_LOOP('',(#{down},#{up}))"));
        Ok(self.add(format!("FACE_BOUND('',#{lp},{})", flag(!inner))))
    }
}
