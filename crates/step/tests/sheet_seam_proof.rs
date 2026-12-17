use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Vec3};
use openkernel_model::*;
fn skin() -> Body {
    let d = NurbsDirection {
        degree: 4,
        knots: KnotVector::bezier(4, 0., 1.).unwrap(),
        count: 5,
    };
    let crown = [0., 45., 100., 80., 20.];
    let shoulder = [0., 12., 90., 120., 35.];
    let points = (0..5)
        .flat_map(|i| {
            (0..5).map(move |j| {
                Vec3::new(
                    i as f64 * 30.,
                    j as f64 * 15.,
                    (crown[i] + shoulder[j] + (i as f64 - 2.) * (j as f64 - 2.) * 4.) * 0.1,
                )
            })
        })
        .collect();
    surface_sheet(
        &NurbsSurface::new(d.clone(), d, points, None)
            .unwrap()
            .into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap()
}
#[test]
fn step_chart_canonicalization_retains_exact_seam_proofs() {
    let base = skin();
    let cuts = [0., 0.25, 0.75, 1.];
    let panels: Vec<_> = cuts
        .windows(2)
        .map(|u| trim_sheet(&base, Interval::new(u[0], u[1]), Interval::new(0., 1.)).unwrap())
        .collect();
    let sewn = sew_sheets(&panels.iter().collect::<Vec<_>>()).unwrap();
    assert_eq!(
        certify_sheet_injective(&sewn).unwrap(),
        SheetInjectivity::Certified
    );
    let text = openkernel_step::write_text(&sewn, openkernel_step::Schema::Ap242).unwrap();
    let read = openkernel_step::read_text(&text).unwrap().remove(0);
    let original = openkernel_xt::write_text(&[&read], &Default::default()).unwrap();
    let canonical = canonicalize_sheet_charts(&read).unwrap();
    assert_eq!(
        certify_sheet_injective(&canonical).unwrap(),
        SheetInjectivity::Certified
    );
    assert_eq!(
        original,
        openkernel_xt::write_text(&[&read], &Default::default()).unwrap()
    );
    assert_eq!(canonical.census(), read.census());
    for (a, b) in read.vertices().zip(canonical.vertices()) {
        assert!(read.position(a).distance(canonical.position(b)) <= read.res_linear());
    }
    for (a, b) in read.curves().zip(canonical.curves()) {
        assert_eq!(read.curve(a).def, canonical.curve(b).def);
    }
    let tolerant = tolerant_sheet(&canonical, 1e-6).unwrap();
    let text = openkernel_xt::write_text(&[&tolerant], &Default::default()).unwrap();
    let imported = openkernel_xt::read_text(&text).unwrap().remove(0);
    assert!(openkernel_topo::check(&imported).is_empty());
    assert_tolerant_roundtrip(&tolerant, &imported);
    for edge in imported.edges() {
        assert_eq!(imported.edge(edge).tolerance, Some(1e-6));
    }
    let unchanged = canonicalize_sheet_charts(&tolerant).unwrap();
    openkernel_topo::compare(&tolerant, &unchanged).unwrap();
    for (a, b) in tolerant.vertices().zip(unchanged.vertices()) {
        assert_eq!(tolerant.position(a), unchanged.position(b));
        assert_eq!(tolerant.vertex(a).tolerance, unchanged.vertex(b).tolerance);
    }
    let again = canonicalize_sheet_charts(&canonical).unwrap();
    assert_eq!(
        openkernel_xt::write_text(&[&canonical], &Default::default()).unwrap(),
        openkernel_xt::write_text(&[&again], &Default::default()).unwrap()
    );
}
#[test]
fn partial_seams_and_shared_corners_have_exact_contact_coverage() {
    let base = skin();
    let a = trim_sheet(&base, Interval::new(0., 0.5), Interval::new(0., 1.)).unwrap();
    let b = trim_sheet(&base, Interval::new(0.5, 1.), Interval::new(0.25, 0.75)).unwrap();
    let joined = canonicalize_sheet_charts(&sew_sheets(&[&a, &b]).unwrap()).unwrap();
    assert_eq!(
        certify_sheet_injective(&joined).unwrap(),
        SheetInjectivity::Certified
    );
    let mut patches = Vec::new();
    for u in [[0., 0.5], [0.5, 1.]] {
        for v in [[0., 0.5], [0.5, 1.]] {
            patches.push(
                trim_sheet(&base, Interval::new(u[0], u[1]), Interval::new(v[0], v[1])).unwrap(),
            );
        }
    }
    let grid = canonicalize_sheet_charts(&sew_sheets(&patches.iter().collect::<Vec<_>>()).unwrap())
        .unwrap();
    assert_eq!(
        certify_sheet_injective(&grid).unwrap(),
        SheetInjectivity::Certified
    );
    assert_eq!(
        certify_sheets_injective(&[&patches[0], &patches[3]]).unwrap(),
        SheetInjectivity::Unresolved
    );
}

#[test]
fn tolerant_exact_surface_traces_retain_intervals_and_directions() {
    for base in [
        skin(),
        trim_sheet(&skin(), Interval::new(0.2, 0.8), Interval::new(0.1, 0.7)).unwrap(),
    ] {
        let tolerant = tolerant_sheet(&base, 1e-6).unwrap();
        for (a, b) in base.edges().zip(tolerant.edges()) {
            let original = base.edge_interval(a).unwrap();
            let (ca, _) = base.edge_curve(a).unwrap();
            for &fin in &tolerant.edge(b).fins {
                let (cb, _) = tolerant.fin_curve(fin).unwrap();
                assert!(matches!(cb, openkernel_geom::Curve::Trimmed(_)));
                let span = tolerant.fin_interval(fin).unwrap();
                let positive = tolerant.fin(fin).sense.is_positive();
                let ends = if positive {
                    [original.start, original.end]
                } else {
                    [original.end, original.start]
                };
                for (t, u) in [span.start, span.end].into_iter().zip(ends) {
                    assert!(cb.point(t).distance(ca.point(u)) < base.res_linear());
                }
            }
        }
        let text = openkernel_xt::write_text(&[&tolerant], &Default::default()).unwrap();
        let imported = openkernel_xt::read_text(&text).unwrap().remove(0);
        assert_tolerant_roundtrip(&tolerant, &imported);
        let twice = tolerant_sheet(&tolerant, 2e-6).unwrap();
        assert_eq!(twice.curves().count(), tolerant.curves().count());
        openkernel_xt::write_text(&[&twice], &Default::default()).unwrap();
    }
}

fn assert_tolerant_roundtrip(a: &Body, b: &Body) {
    assert!(openkernel_topo::check(b).is_empty());
    let mut counts = a.census();
    // Standalone SP carriers become owned trim bases on import.
    counts.curves = b.census().curves;
    assert_eq!(counts, b.census());
    for (a_fin, b_fin) in a.fins().zip(b.fins()) {
        let (ca, sa) = a.fin_curve(a_fin).unwrap();
        let (cb, sb) = b.fin_curve(b_fin).unwrap();
        assert_eq!(ca, cb);
        assert_eq!(sa, sb);
        assert_eq!(a.fin_interval(a_fin), b.fin_interval(b_fin));
    }
    for (va, vb) in a.vertices().zip(b.vertices()) {
        assert_eq!(a.position(va), b.position(vb));
        assert_eq!(a.vertex(va).tolerance, b.vertex(vb).tolerance);
    }
}
