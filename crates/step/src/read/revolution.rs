//! Select the regular lobe of a circular spindle revolution from face trims.
use super::{Model, Result, Surface};
use openkernel_topo::SurfaceId;

impl Model<'_> {
    pub(super) fn revolution_branch(
        &mut self,
        source: u32,
        support: SurfaceId,
        bounds: &[u32],
    ) -> Result<SurfaceId> {
        if !matches!(self.data.parts(source), Some([r]) if r.name == "SURFACE_OF_REVOLUTION") {
            return Ok(support);
        }
        let entity = self.body.surface(support);
        let Some(Surface::Torus(torus)) = entity.def.as_basic() else {
            return Ok(support);
        };
        if torus.major_radius <= 0. || torus.major_radius >= torus.minor_radius {
            return Ok(support);
        }
        let orientation = entity.sense;
        let positive = Surface::Torus(*torus);
        let mut lemon = *torus;
        lemon.major_radius = -lemon.major_radius;
        let negative = Surface::Torus(lemon);
        let (mut positive_error, mut negative_error) = (0_f64, 0_f64);
        for &bound in bounds {
            let loop_id = self.get(bound)?.link(bound, 1)?;
            if self.get(loop_id)?.name != "EDGE_LOOP" {
                continue;
            }
            for use_id in self.get(loop_id)?.links(loop_id, 1)? {
                let edge_id = self.expect(use_id, "ORIENTED_EDGE")?.link(use_id, 3)?;
                let edge = self.expect(edge_id, "EDGE_CURVE")?;
                for endpoint in [1, 2] {
                    let point = self.vertex_point(edge.link(edge_id, endpoint)?)?;
                    positive_error = positive_error.max(positive.distance_to(point));
                    negative_error = negative_error.max(negative.distance_to(point));
                }
            }
        }
        // Poles belong to both lobes and provide no evidence. Select the
        // other lobe only when all trim vertices fit it and some exclude the
        // default lobe. The normal reverses under (u,v) -> (u+pi,pi-v).
        // Full edge/face validation still rejects crossing or mixed lobes.
        let tolerance = self.body.res_linear();
        if negative_error <= tolerance && positive_error > tolerance {
            Ok(self.body.add_surface(negative, orientation.flipped()))
        } else {
            Ok(support)
        }
    }
}
