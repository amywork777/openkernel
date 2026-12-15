use openkernel_geom::{Curve, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, cylinder, mass_properties, split_by_plane};
use openkernel_step::{read_plane_cut, read_text, write_plane_cut, Schema};

#[test]
fn preserve_off_axis_torus_sections_as_a_half_space_intersection() {
    let rod = cylinder(&Frame::world(), 0.01, 0.03).unwrap();
    let rounded = blend_edges(&rod, &rod.edges().collect::<Vec<_>>(), 0.002).unwrap();
    for schema in [Schema::Ap214, Schema::Ap242] {
        let plane = Plane::new(Vec3::X * 0.005, Vec3::X, Vec3::Y).unwrap();
        let file = write_plane_cut(&rounded, plane, schema).unwrap();
        assert!(file.contains("TOROIDAL_SURFACE("));
        assert!(file.contains("CSG_SHAPE_REPRESENTATION("));
        assert!(!file.contains("B_SPLINE_CURVE"));
        assert!(read_text(&file).is_err());
        assert!(openkernel_step::read_with_pmi(&file).is_err());
        assert!(read_plane_cut(&file.replace(".INTERSECTION.", ".UNION.")).is_err());
        let reversed = file
            .lines()
            .map(|l| {
                if l.contains("=HALF_SPACE_SOLID(") {
                    l.replace(".T.", ".F.")
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(read_plane_cut(&reversed).unwrap().1.normal, -plane.normal);
        let (full, p) = read_plane_cut(&file).unwrap();
        assert_eq!((p.point, p.normal), (plane.point, plane.normal));
        let cut = split_by_plane(&full, p.point, p.normal)
            .unwrap()
            .below
            .unwrap();
        assert!(openkernel_topo::check(&cut).is_empty());
        let mut count = 0;
        for edge in cut.edges() {
            if let Some((Curve::Intersection(branch), _)) = cut.edge_curve(edge) {
                count += 1;
                for sample in branch.chart() {
                    let v = sample.point;
                    assert!((v.x - 0.005).abs() < 1e-10);
                    let z = v.z.min(0.03 - v.z) - 0.002;
                    assert!(((v.x.hypot(v.y) - 0.008).hypot(z) - 0.002).abs() < 1e-10);
                }
            }
        }
        assert_eq!(count, 4);
        // Opposite order: trim the cylinder first, then round only its two arcs.
        let d = split_by_plane(&rod, plane.point, plane.normal)
            .unwrap()
            .below
            .unwrap();
        let arcs = d
            .edges()
            .filter(|&e| matches!(d.edge_curve(e), Some((Curve::Circle(_), _))))
            .collect::<Vec<_>>();
        let direct = blend_edges(&d, &arcs, 0.002).unwrap();
        let (a, b) = (
            mass_properties(&cut).unwrap(),
            mass_properties(&direct).unwrap(),
        );
        assert!((a.volume - b.volume).abs() < 1e-14 && a.centre.distance(b.centre) < 1e-10);
    }
}
