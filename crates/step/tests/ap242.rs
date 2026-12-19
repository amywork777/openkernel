use openkernel_math::Frame;
use openkernel_model::cylinder;
use openkernel_step::{read_text, write_text, Schema};

#[test]
fn ap242_identifies_the_protocol_and_preserves_a_solid() {
    let body = cylinder(&Frame::world(), 0.02, 0.03).unwrap();
    let file = write_text(&body, Schema::Ap242).unwrap();
    assert!(file.contains(
        "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {1 0 10303 442 1 1 4 }'));"
    ));
    assert!(file.contains("APPLICATION_PROTOCOL_DEFINITION('international standard','ap242_managed_model_based_3d_engineering',2013,"));
    assert!(file.contains("APPLICATION_CONTEXT('Managed model based 3d engineering')"));
    let parts = read_text(&file).unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].census(), body.census());
    assert_eq!(write_text(&parts[0], Schema::Ap242).unwrap(), file);
}

#[test]
fn tessellation_uses_the_exact_shapes_context_and_one_based_indices() {
    use openkernel_model::{tessellate, FacetOptions};
    use openkernel_step::{
        part21::{parse, Value::*},
        write_with_tessellation,
    };
    let body = cylinder(&Frame::world(), 1., 2.).unwrap();
    let mesh = tessellate(&body, &FacetOptions::default()).unwrap();
    let file = write_with_tessellation(&body, &mesh.points, &mesh.triangles).unwrap();
    let doc = parse(&file).unwrap();
    let entity = |name: &str| {
        let (&id, records) = doc.data.iter().find(|(_, rs)| rs[0].name == name).unwrap();
        (Ref(id), &records[0].args)
    };
    let (coords, args) = entity("COORDINATES_LIST");
    assert_eq!(args[1], Real(mesh.points.len() as f64));
    assert_eq!(
        args[2],
        List(
            mesh.points
                .iter()
                .map(|p| List(vec![Real(p.x), Real(p.y), Real(p.z)]))
                .collect()
        )
    );
    let (set, args) = entity("TRIANGULATED_SURFACE_SET");
    assert_eq!(args[1], coords);
    assert_eq!(args[2], Real(mesh.points.len() as f64));
    assert_eq!(&args[3..5], &[List(vec![]), List(vec![])]);
    assert_eq!(
        args[5],
        List(
            mesh.triangles
                .iter()
                .map(|tri| List(tri.iter().map(|&i| Real(f64::from(i) + 1.)).collect()))
                .collect()
        )
    );
    let (exact, brep) = entity("ADVANCED_BREP_SHAPE_REPRESENTATION");
    let (repr, tess) = entity("TESSELLATED_SHAPE_REPRESENTATION");
    assert_eq!(tess[1], List(vec![set]));
    assert_eq!(tess[2], brep[2]);
    assert_eq!(
        &entity("REPRESENTATION_RELATIONSHIP").1[2..],
        &[exact, repr]
    );
    assert_eq!(read_text(&file).unwrap()[0].census(), body.census());
    let imported = openkernel_step::read_tessellated(&file).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].points, mesh.points);
    assert_eq!(imported[0].triangles, mesh.triangles);
    for bad in [vec![], vec![[0, 0, 1]], vec![[0, 1, u32::MAX]]] {
        assert!(write_with_tessellation(&body, &mesh.points, &bad).is_err());
    }
}

#[test]
fn form_tolerances_follow_their_faces_and_length_units() {
    use openkernel_geom::Surface;
    use openkernel_step::{read_with_pmi, write_with_pmi, FormKind::*, FormTolerance};
    let body = cylinder(&Frame::world(), 0.02, 0.03).unwrap();
    let wall = body
        .faces()
        .find(|&f| {
            matches!(
                body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cylinder(_))
            )
        })
        .unwrap();
    let cap = body.faces().find(|&f| f != wall).unwrap();
    let flat = FormTolerance {
        face: cap,
        kind: Flatness,
        magnitude: 0.00002,
    };
    let round = FormTolerance {
        face: wall,
        kind: Cylindricity,
        magnitude: 0.00004,
    };
    let file = write_with_pmi(&body, &[round, flat]).unwrap();
    assert_eq!(file.matches("GEOMETRIC_ITEM_SPECIFIC_USAGE(").count(), 2);
    assert!(file.contains("CYLINDRICITY_TOLERANCE(") && file.contains("FLATNESS_TOLERANCE("));
    let (restored, pmi) = read_with_pmi(&file).unwrap();
    assert_eq!(restored.census(), body.census());
    assert_eq!(pmi, [round, flat]);
    assert_eq!(write_with_pmi(&restored, &pmi).unwrap(), file);
    // Independent specifications on one surface share the shape aspect.
    let circular = FormTolerance {
        kind: Roundness,
        magnitude: 0.00001,
        ..round
    };
    let profile = FormTolerance {
        kind: SurfaceProfile,
        magnitude: 0.00003,
        ..round
    };
    let shared = write_with_pmi(&body, &[circular, profile, flat]).unwrap();
    assert_eq!(shared.matches("GEOMETRIC_ITEM_SPECIFIC_USAGE(").count(), 2);
    assert!(shared.contains("ROUNDNESS_TOLERANCE("));
    assert!(shared.contains("SURFACE_PROFILE_TOLERANCE("));
    let (copy, readings) = read_with_pmi(&shared).unwrap();
    assert_eq!(readings, [circular, profile, flat]);
    assert_eq!(write_with_pmi(&copy, &readings).unwrap(), shared);
    assert!(write_with_pmi(
        &body,
        &[FormTolerance {
            face: cap,
            ..circular
        }]
    )
    .is_err());
    assert!(read_with_pmi(&shared.replace("FLATNESS_TOLERANCE", "ROUNDNESS_TOLERANCE")).is_err());

    // PMI may use a different length unit than the representation.
    let mm = file
        .replace(
            "DATA;",
            "DATA;\n#99999=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));",
        )
        .lines()
        .map(|l| {
            if l.contains("=LENGTH_MEASURE_WITH_UNIT(") {
                format!(
                    "{}=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.025),#99999);",
                    l.split('=').next().unwrap()
                )
            } else {
                l.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (_, pmi) = read_with_pmi(&mm).unwrap();
    assert_eq!(pmi.len(), 2);
    assert!(pmi.iter().all(|t| (t.magnitude - 0.000025).abs() < 1e-15));
    assert!(read_with_pmi(&mm.replace("LENGTH_MEASURE(0.025)", "LENGTH_MEASURE(-1.)")).is_err());
    assert!(read_with_pmi(&file.replace("CYLINDRICITY_TOLERANCE", "FLATNESS_TOLERANCE")).is_err());
    assert!(read_with_pmi(&file.replace("GEOMETRIC_ITEM_SPECIFIC_USAGE", "MISSING")).is_err());
    assert!(write_with_pmi(&body, &[FormTolerance { face: wall, ..flat }]).is_err());
    for magnitude in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(write_with_pmi(&body, &[FormTolerance { magnitude, ..flat }]).is_err());
    }
}

#[test]
fn roundness_on_cone_and_sphere() {
    use openkernel_geom::Surface;
    use openkernel_model::{cone, sphere};
    use openkernel_step::{read_with_pmi, write_with_pmi, FormKind, FormTolerance};
    for body in [
        cone(&Frame::world(), 0.02, 0.01, 0.03).unwrap(),
        sphere(&Frame::world(), 0.01).unwrap(),
    ] {
        let face = body
            .faces()
            .find(|&f| {
                matches!(
                    body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Cone(_) | Surface::Sphere(_))
                )
            })
            .unwrap();
        let spec = FormTolerance {
            face,
            kind: FormKind::Roundness,
            magnitude: 0.00005,
        };
        let text = write_with_pmi(&body, &[spec]).unwrap();
        let (copy, specs) = read_with_pmi(&text).unwrap();
        assert_eq!(specs, [spec]);
        assert_eq!(write_with_pmi(&copy, &specs).unwrap(), text);
    }
}

#[test]
fn two_orientation_tolerances_share_a_primary_datum() {
    use openkernel_step::{
        read_with_datums, write_with_datums, DatumKind, DatumTolerance, FormKind, FormTolerance,
    };
    let body = openkernel_model::block(&Frame::world(), 0.01, 0.02, 0.03).unwrap();
    let f = body.faces().collect::<Vec<_>>();
    let parallel = DatumTolerance {
        face: f[5],
        datum_face: f[4],
        datum: 'A',
        kind: DatumKind::Parallelism,
        magnitude: 0.00002,
    };
    let perp = DatumTolerance {
        face: f[1],
        kind: DatumKind::Perpendicularity,
        magnitude: 0.00003,
        ..parallel
    };
    let flat = FormTolerance {
        face: f[5],
        kind: FormKind::Flatness,
        magnitude: 0.00001,
    };
    let file = write_with_datums(&body, &[flat], &[parallel, perp]).unwrap();
    for tag in [
        "DATUM_SYSTEM(",
        "DATUM_FEATURE(",
        "DATUM_REFERENCE_COMPARTMENT(",
    ] {
        assert_eq!(file.matches(tag).count(), 1);
    }
    let (copy, forms, oriented) = read_with_datums(&file).unwrap();
    assert_eq!(forms, [flat]);
    assert_eq!(oriented, [parallel, perp]);
    let saved = write_with_datums(&copy, &forms, &oriented).unwrap();
    let (_, forms2, oriented2) = read_with_datums(&saved).unwrap();
    assert_eq!((forms2, oriented2), (forms, oriented));
    assert_eq!(openkernel_step::read_with_pmi(&file).unwrap().1, [flat]);
    for bad in [
        file.replace("DATUM_FEATURE(", "SHAPE_ASPECT("),
        file.replace("SHAPE_ASPECT_RELATIONSHIP(", "MISSING("),
        file.replace("'A'", "'AA'"),
        file.lines()
            .map(|l| {
                if l.contains("=DATUM_REFERENCE_COMPARTMENT(") {
                    l.replace(",$);", ",(.BASIC.));")
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        file.replace(
            "GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE((#",
            "GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE((#99999,#",
        ),
    ] {
        assert!(read_with_datums(&bad).is_err());
    }
    for bad in [
        DatumTolerance {
            datum_face: f[5],
            ..parallel
        },
        DatumTolerance {
            datum_face: f[3],
            ..perp
        },
        DatumTolerance {
            magnitude: f64::NAN,
            ..perp
        },
        DatumTolerance { datum: '?', ..perp },
    ] {
        assert!(write_with_datums(&body, &[], &[parallel, bad]).is_err());
    }
}

#[test]
fn tessellated_only_shape_expands_indexed_strips_and_fans_without_a_brep() {
    use openkernel_math::Vec3;
    use openkernel_step::read_tessellated;

    let file = "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('AP242 triangle shape'),'2;1');
ENDSEC;
DATA;
#1=COORDINATES_LIST('',4,((0.,0.,0.),(2.,0.,0.),(0.,2.,0.),(2.,2.,0.)));
#2=COMPLEX_TRIANGULATED_FACE('',#1,4,(),$,(4,3,2,1),((4,3,2,1)),());
#3=COMPLEX_TRIANGULATED_FACE('',#1,4,(),$,(1,2,4,3),(),((1,2,3,4)));
#4=TESSELLATED_SHELL('',(#2,#3),$);
#5=TESSELLATED_SHAPE_REPRESENTATION('',(#4),#6);
#6=(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#7))
    REPRESENTATION_CONTEXT('',''));
#7=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));
ENDSEC;
END-ISO-10303-21;";
    let meshes = read_tessellated(file).unwrap();
    assert_eq!(meshes.len(), 1);
    assert_eq!(
        meshes[0].points,
        [
            Vec3::ZERO,
            Vec3::X * 0.002,
            Vec3::Y * 0.002,
            Vec3::new(0.002, 0.002, 0.)
        ]
    );
    assert_eq!(
        meshes[0].triangles,
        [[0, 2, 1], [1, 2, 3], [0, 3, 1], [0, 2, 3]]
    );
    assert!(read_text(file).is_err());
    let out_of_range = file.replace("(4,3,2,1),((4,3,2,1))", "(5,3,2,1),((4,3,2,1))");
    assert!(read_tessellated(&out_of_range).is_err());
}

#[test]
fn closed_triangle_shell_becomes_an_explicit_faceted_solid() {
    use openkernel_math::Vec3;
    use openkernel_model::mass_properties;
    use openkernel_step::TessellatedMesh;
    for scale in [0.001, 1., 100.] {
        for reversed in [false, true] {
            let mut mesh = TessellatedMesh {
                points: vec![
                    Vec3::ZERO,
                    Vec3::X * scale,
                    Vec3::Y * scale,
                    Vec3::Z * scale,
                ],
                triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
            };
            if reversed {
                for tri in &mut mesh.triangles {
                    tri.swap(1, 2);
                }
            }
            let body = mesh.to_faceted_solid().unwrap();
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!(body.census().faces, 4);
            let mass = mass_properties(&body).unwrap();
            assert!((mass.volume - scale.powi(3) / 6.).abs() < scale.powi(3) * 1e-12);
            let step = write_text(&body, Schema::Ap242).unwrap();
            let copy = read_text(&step).unwrap().remove(0);
            assert!(
                (mass_properties(&copy).unwrap().volume - mass.volume).abs()
                    < scale.powi(3) * 1e-12
            );
            let mut open = mesh.clone();
            open.triangles.pop();
            assert!(open.to_faceted_solid().is_err());
            let mut inconsistent = mesh.clone();
            inconsistent.triangles[0].swap(1, 2);
            assert!(inconsistent.to_faceted_solid().is_err());
            let mut duplicate = mesh.clone();
            duplicate.triangles.push(mesh.triangles[0]);
            assert!(duplicate.to_faceted_solid().is_err());
            let mut bad_index = mesh.clone();
            bad_index.triangles[0][0] = u32::MAX;
            assert!(bad_index.to_faceted_solid().is_err());
        }
    }
}
