//! Curved trims close to a sphere pole must not create multiple triangle fans.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    copy_under, cylinder, mass_properties, sphere, subtract, tessellate, FacetOptions,
};
use openkernel_topo::check;
#[test]
fn eccentric_bores_keep_polar_meshes_closed_and_accurate() {
    for scale in [0.001, 0.018326353540939813, 1.0] {
        for (r, x, y) in [
            (0.16125658, 0.0511582, 0.2049582),
            (0.16, 0.05, 0.21),
            (0.18, 0.04, 0.19),
        ] {
            let ball = sphere(&Frame::world(), scale).unwrap();
            let bore = cylinder(
                &Frame::at(Vec3::new(x, y, -2.0) * scale),
                r * scale,
                4.0 * scale,
            )
            .unwrap();
            let cut = subtract(&ball, &bore).unwrap();
            for angle in [0.0, 0.7768778516585967, 1.7] {
                let transform = Transform::rotation(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), angle)
                    .unwrap()
                    .then(&Transform::translation(Vec3::new(0.05, 0.2, 3.4) * scale));
                let body = copy_under(&cut, &transform);
                assert_eq!(check(&body), []);
                let chord = scale * 0.001;
                let mesh = tessellate(&body, &FacetOptions::new(chord, 0.16)).unwrap();
                assert!(
                    mesh.is_closed(),
                    "scale {scale}, bore {r} {x} {y}, rotation {angle}"
                );
                assert!(
                    (mesh.volume() / mass_properties(&body).unwrap().volume - 1.0).abs() < 0.005
                );
                for ((triangle, face), normals) in
                    mesh.triangles.iter().zip(&mesh.faces).zip(&mesh.normals)
                {
                    let p = triangle.map(|i| mesh.points[i as usize]);
                    let surface = body
                        .surface(body.face(*face).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    for k in 0..3 {
                        let (a, b) = (normals[k], normals[(k + 1) % 3]);
                        assert!(a.cross(b).norm().atan2(a.dot(b)) <= 0.16 + 1e-9);
                        assert!(
                            surface.signed_distance((p[k] + p[(k + 1) % 3]) * 0.5).abs()
                                <= chord * 1.01
                        );
                    }
                    assert!(
                        surface.signed_distance((p[0] + p[1] + p[2]) / 3.0).abs() <= chord * 1.01
                    );
                }
            }
        }
    }
}
