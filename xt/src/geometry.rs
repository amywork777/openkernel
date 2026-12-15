//! Decode analytic definitions using the same frames as the kernel.
use crate::Node;
use openkernel_geom::{Curve, Surface};

pub(crate) fn curve(node: Node) -> Option<(u32, Curve, crate::Sense)> {
    match node {
        Node::Ellipse {
            id,
            sense,
            center,
            normal,
            x_axis,
            major_radius,
            minor_radius,
            ..
        } => Some((
            id,
            Curve::Ellipse(openkernel_geom::Ellipse {
                centre: center.into(),
                normal: normal.into(),
                x_axis: x_axis.into(),
                major_radius,
                minor_radius,
            }),
            sense,
        )),
        Node::Line {
            id,
            origin,
            direction,
            sense,
            ..
        } => Some((
            id,
            Curve::Line(openkernel_geom::Line {
                point: origin.into(),
                direction: direction.into(),
            }),
            sense,
        )),
        Node::Circle {
            id,
            center,
            normal,
            x_axis,
            radius,
            sense,
            ..
        } => Some((
            id,
            Curve::Circle(openkernel_geom::Circle {
                centre: center.into(),
                normal: normal.into(),
                x_axis: x_axis.into(),
                radius,
            }),
            sense,
        )),
        _ => None,
    }
}

pub(crate) fn surface(node: Node) -> Option<(u32, Surface, crate::Sense)> {
    match node {
        Node::Cone {
            id,
            sense,
            origin,
            axis,
            radius,
            sin_half_angle,
            cos_half_angle,
            x_axis,
            ..
        } => Some((
            id,
            Surface::Cone(openkernel_geom::Cone {
                point: origin.into(),
                // Version 12 exchange uses an axis towards increasing radius.
                // The core follows the printed formula on p. 57. Negating
                // longitude restores its frame and reverses the normal.
                axis: -openkernel_math::Vec3::from(axis),
                radius,
                sin_half_angle,
                cos_half_angle,
                x_axis: x_axis.into(),
            }),
            sense.flipped(),
        )),
        Node::Torus {
            id,
            sense,
            center,
            axis,
            major_radius,
            minor_radius,
            x_axis,
            ..
        } => Some((
            id,
            Surface::Torus(openkernel_geom::Torus {
                centre: center.into(),
                axis: axis.into(),
                major_radius,
                minor_radius,
                x_axis: x_axis.into(),
            }),
            sense,
        )),
        Node::Sphere {
            id,
            center,
            radius,
            axis,
            x_axis,
            sense,
            ..
        } => Some((
            id,
            Surface::Sphere(openkernel_geom::Sphere {
                centre: center.into(),
                radius,
                axis: axis.into(),
                x_axis: x_axis.into(),
            }),
            sense,
        )),
        Node::Cylinder {
            id,
            origin,
            axis,
            radius,
            x_axis,
            sense,
            ..
        } => Some((
            id,
            Surface::Cylinder(openkernel_geom::Cylinder {
                point: origin.into(),
                radius,
                axis: axis.into(),
                x_axis: x_axis.into(),
            }),
            sense,
        )),
        Node::Plane {
            id,
            origin,
            normal,
            x_axis,
            sense,
            ..
        } => Some((
            id,
            Surface::Plane(openkernel_geom::Plane {
                point: origin.into(),
                normal: normal.into(),
                x_axis: x_axis.into(),
            }),
            sense,
        )),
        _ => None,
    }
}

impl crate::Part {
    /// Analytic parallel surfaces with the original parameterization.
    /// The offset uses the sensed normal (public XT pp. 65–66).
    pub(crate) fn parallel(&self, i: crate::Index) -> crate::Result<(Surface, crate::Sense)> {
        use crate::{Error, Status};
        let Node::Offset {
            basis,
            distance,
            sense,
            check,
            ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "expected offset surface"));
        };
        let (_, mut s, base) =
            surface(self.node(basis)?).ok_or(Error::Unsupported("non-analytic offset basis"))?;
        let sense = if matches!(s, Surface::Cone(_)) {
            sense.flipped()
        } else {
            sense
        };
        if base != sense || check == Status::Invalid {
            return Err(Error::InvalidNode(
                i,
                "invalid offset sense or check status",
            ));
        }
        let d = distance * base.sign();
        match &mut s {
            Surface::Plane(p) => p.point += p.normal * d,
            Surface::Cylinder(c) => c.radius += d,
            Surface::Sphere(s) => s.radius += d,
            Surface::Torus(t)
                if t.major_radius > t.minor_radius && t.major_radius > t.minor_radius + d =>
            {
                t.minor_radius += d
            }
            Surface::Cone(c) => {
                // du × dv points inward and toward the negative axis.
                c.point -= c.axis * (d * c.sin_half_angle);
                c.radius -= d * c.cos_half_angle;
            }
            _ => return Err(Error::Unsupported("singular or unsupported offset")),
        }
        s.validate()
            .map_err(|_| Error::InvalidNode(i, "degenerate parallel surface"))?;
        Ok((s, sense))
    }
}
