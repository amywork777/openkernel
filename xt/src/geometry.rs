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
                axis: axis.into(),
                radius,
                sin_half_angle,
                cos_half_angle,
                x_axis: x_axis.into(),
            }),
            sense,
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
