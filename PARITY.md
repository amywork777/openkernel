# Native Onshape comparison · 2026-12-15

**Historical baseline.** See the [fresh holdouts and measurement controls](PRECISION.md) for the subsequent slot and rib changes and the latest scores.

On the 660-case main sweep, `parasolid-compat` matched all five checks on
**476 cases (72.1%)**, up from **462 (70.0%)** in exact mode. Solid counts
agreed in all 660. Face counts also agreed in 650. Volume and area together
agreed in 566 (85.8%), up from 551 (83.5%). No case that passed all checks
in exact mode failed in compatibility mode.

[Every local and native measurement](onshape-referee/parity-results.csv) ·
[Inputs and cached native results](onshape-referee/parity-2026-12-15.jsonl) ·
[Resolution probes](onshape-referee/resolution-probes.csv)

## Reading the tables

- **All** requires the same solid and face counts, volume, area and centroid.
  These checks cannot establish that every edge and face is identical.
- **V+A** requires the same solid count, volume and area. Each measurement
  uses the existing fuzz tolerance of 1e−7 relative or 1e−13 absolute in SI.
- **Counts** requires the same number of solids and faces. Centroid error
  uses Euclidean distance at most 1e−8 m. The native calls use high-accuracy
  volume, face area and the centroid from evApproximateMassProperties.
  Approximate integration may contribute to discrepancies on curved faces.
- The main sample covers nine suites, 63 distinct part generators, ordinary
  and stress inputs, and seeds 1, 42, 777, 2026 and 9001. The contact suite
  checks the jaws at three positions per seed and setting.
- **Holdout** covers eight generators on seeds 31415 and 65537, after the
  model rules were chosen. **Disputed** reuses the historical 23 from the
  [original comparison](REFEREE.md#nearly-parallel-blocks--native-onshape-run--2026-12-15).
  These two checks are separate from the main sample. Seed 42 index 2
  appears in both the main and disputed sets.

## By suite

| Suite | Family | N | Exact all | Compat all | Exact V+A | Compat V+A | Compat counts |
|---|---|---:|---:|---:|---:|---:|---:|
| classic | All | 80 | 65 (81.2%) | 74 (92.5%) | 65 (81.2%) | 75 (93.8%) | 80 (100.0%) |
| clearance | All | 80 | 70 (87.5%) | 70 (87.5%) | 80 (100.0%) | 80 (100.0%) | 80 (100.0%) |
| contact | All | 30 | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) |
| disputed | All | 23 | 0 (0.0%) | 23 (100.0%) | 0 (0.0%) | 23 (100.0%) | 23 (100.0%) |
| extended | All | 80 | 46 (57.5%) | 46 (57.5%) | 69 (86.2%) | 69 (86.2%) | 80 (100.0%) |
| holdout | All | 32 | 16 (50.0%) | 21 (65.6%) | 16 (50.0%) | 22 (68.8%) | 28 (87.5%) |
| machined | All | 80 | 69 (86.2%) | 69 (86.2%) | 75 (93.8%) | 75 (93.8%) | 80 (100.0%) |
| oblique | All | 80 | 27 (33.8%) | 27 (33.8%) | 49 (61.3%) | 49 (61.3%) | 80 (100.0%) |
| opposed | All | 30 | 23 (76.7%) | 23 (76.7%) | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) |
| production | All | 120 | 100 (83.3%) | 105 (87.5%) | 100 (83.3%) | 105 (87.5%) | 110 (91.7%) |
| spherical | All | 80 | 32 (40.0%) | 32 (40.0%) | 53 (66.2%) | 53 (66.2%) | 80 (100.0%) |

## What changes in compatibility mode

Use `openkernel_model::BooleanMode::ParasolidCompat.apply(&a, &b, op, &options)`
or `apply_many` with a tool slice. The default is `BooleanMode::Exact`.
Existing entry points retain their behavior. The mode is chosen at the
call site. OpenKernel keeps its 1e−8 m default linear resolution and
1e−11 rad angular tolerance. The latter is an OpenKernel choice. Neither
the rotated vertices nor the distance sweep establishes a universal
Parasolid angular cutoff.

**Corner-aligned blocks.** At the same angle, larger blocks can acquire
two extra faces. With 100 × 80 mm stock and a 5 μrad rotation, the
intersection still has six faces. The bottom vertices moved even when
the volume barely changed. A global angular snap would lose that motion.
The observed transition followed transverse travel near 10 μm. The
compatibility path requires two nominally shared sides, a common
extrusion direction and partial overlap in height. It intersects the
two stock planes with the other two rotated tool planes. For a union,
it aligns the upper block and imprints the contact boundary. The native
upper side normals can still be tilted. This is an approximation of the
measured boundary, with all 23 historical cases passing the five checks.

**Thin floors and walls.** The T-slot and rib probes changed behavior
between 10 and 10.1 μm, while the counterbore and annular groove probes
changed between 9 and 9.9 μm. A radial drill could still remove material
at 0.02 μm overlap. The rule therefore acts only on selected flat exits,
circular shoulders and coaxial posts. Extending a cutter can split a
part into separate solids. The implementation uses a 10 μm band, retains
the through-drill radius and checks the resulting body. Annotated or
tolerant operands, nonstandard resolutions and custom Boolean tolerances
retain exact processing.

**Remaining differences.** The main sweep still has 184 failures under
the full check. In 90 cases V+A passed and centroid did not. Matching
counts on drilled posts, seal grooves and counterbores did not remove all
measurement errors. The largest relative area differences on the five stress cases per
generator fell from 2.72% to 0.0010% on counterbores, 18.10% to 0.0036%
on drilled posts and 13.08% to 0.0026% on annular grooves. Five vent panels
and five ribbed parts still disagree on face count. The worst vent panel
has a 6.18% area difference. Rib measurements changed with construction
order, so the comparisons use the same rib joins as the local generator.
The compatibility path makes no general adjustment for curved integration,
rib seams or nearly touching vent slots.

## By family

| Suite | Family | N | Exact all | Compat all | Exact V+A | Compat V+A | Compat counts |
|---|---|---:|---:|---:|---:|---:|---:|
| classic | boss | 10 | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 10 (100.0%) |
| classic | breakout | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| classic | common | 10 | 5 (50.0%) | 10 (100.0%) | 5 (50.0%) | 10 (100.0%) | 10 (100.0%) |
| classic | cross | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| classic | fuse | 10 | 5 (50.0%) | 9 (90.0%) | 5 (50.0%) | 10 (100.0%) | 10 (100.0%) |
| classic | plate | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| classic | rim | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| classic | round | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | button | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | eccentric | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | gasket | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | link | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | miter | 10 | 0 (0.0%) | 0 (0.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | nozzle | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | register | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| clearance | standpipe | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| contact | jaws | 30 | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) | 30 (100.0%) |
| disputed | common | 18 | 0 (0.0%) | 18 (100.0%) | 0 (0.0%) | 18 (100.0%) | 18 (100.0%) |
| disputed | fuse | 5 | 0 (0.0%) | 5 (100.0%) | 0 (0.0%) | 5 (100.0%) | 5 (100.0%) |
| extended | barrel | 10 | 3 (30.0%) | 3 (30.0%) | 7 (70.0%) | 7 (70.0%) | 10 (100.0%) |
| extended | bevel | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| extended | cup | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| extended | hub | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| extended | lobed | 10 | 0 (0.0%) | 0 (0.0%) | 8 (80.0%) | 8 (80.0%) | 10 (100.0%) |
| extended | pierced | 10 | 0 (0.0%) | 0 (0.0%) | 7 (70.0%) | 7 (70.0%) | 10 (100.0%) |
| extended | slice | 10 | 3 (30.0%) | 3 (30.0%) | 7 (70.0%) | 7 (70.0%) | 10 (100.0%) |
| extended | tray | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| holdout | boss | 4 | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 4 (100.0%) |
| holdout | common | 4 | 2 (50.0%) | 4 (100.0%) | 2 (50.0%) | 4 (100.0%) | 4 (100.0%) |
| holdout | counterbore | 4 | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 4 (100.0%) |
| holdout | fuse | 4 | 2 (50.0%) | 3 (75.0%) | 2 (50.0%) | 4 (100.0%) | 4 (100.0%) |
| holdout | ribs | 4 | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) |
| holdout | seal | 4 | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 4 (100.0%) |
| holdout | tslot | 4 | 2 (50.0%) | 4 (100.0%) | 2 (50.0%) | 4 (100.0%) | 4 (100.0%) |
| holdout | vents | 4 | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) | 2 (50.0%) |
| machined | counterbore | 10 | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 10 (100.0%) |
| machined | countersink | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| machined | dish | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| machined | flange | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| machined | overlap | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| machined | reducer | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| machined | slant | 10 | 4 (40.0%) | 4 (40.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| machined | socket | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| oblique | funnel | 10 | 1 (10.0%) | 1 (10.0%) | 3 (30.0%) | 3 (30.0%) | 10 (100.0%) |
| oblique | hood | 10 | 3 (30.0%) | 3 (30.0%) | 6 (60.0%) | 6 (60.0%) | 10 (100.0%) |
| oblique | perfs | 10 | 2 (20.0%) | 2 (20.0%) | 8 (80.0%) | 8 (80.0%) | 10 (100.0%) |
| oblique | riser | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| oblique | seat | 10 | 0 (0.0%) | 0 (0.0%) | 2 (20.0%) | 2 (20.0%) | 10 (100.0%) |
| oblique | shim | 10 | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 10 (100.0%) |
| oblique | splay | 10 | 8 (80.0%) | 8 (80.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| oblique | stand | 10 | 3 (30.0%) | 3 (30.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| opposed | balljoint | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| opposed | ballseat | 10 | 5 (50.0%) | 5 (50.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| opposed | flats | 10 | 8 (80.0%) | 8 (80.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | angle | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | cap | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | channel | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | jaws | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | keyway | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | latch | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | posts | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| production | ribs | 10 | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) |
| production | seal | 10 | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 10 (100.0%) |
| production | tslot | 10 | 5 (50.0%) | 10 (100.0%) | 5 (50.0%) | 10 (100.0%) | 10 (100.0%) |
| production | vents | 10 | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) | 5 (50.0%) |
| production | zclip | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| spherical | coin | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| spherical | crown | 10 | 1 (10.0%) | 1 (10.0%) | 4 (40.0%) | 4 (40.0%) | 10 (100.0%) |
| spherical | dimple | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |
| spherical | optic | 10 | 0 (0.0%) | 0 (0.0%) | 3 (30.0%) | 3 (30.0%) | 10 (100.0%) |
| spherical | race | 10 | 0 (0.0%) | 0 (0.0%) | 4 (40.0%) | 4 (40.0%) | 10 (100.0%) |
| spherical | scallop | 10 | 1 (10.0%) | 1 (10.0%) | 9 (90.0%) | 9 (90.0%) | 10 (100.0%) |
| spherical | shade | 10 | 0 (0.0%) | 0 (0.0%) | 3 (30.0%) | 3 (30.0%) | 10 (100.0%) |
| spherical | stud | 10 | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) | 10 (100.0%) |

## Offline replay

Build the single-part example and replay both policies from the repository
root. These commands make no Onshape calls. The replay requires Python
3.10 or later and no extra packages.

```sh
cargo build --locked --release -p openkernel-bench --features rayon --example part_fuzz
python3 -B onshape-referee/parity.py "${CARGO_TARGET_DIR:-target}/release/examples/part_fuzz" /tmp/parity.csv --families
```

Each JSON line holds suite, seed, stress flag, index, kind, seven arguments
and the native measurement vector. The first six arguments use millimetres.
The last is dimensionless or in radians. The result gives solids, faces,
volume in m³, area in m² and centroid in metres. Holdout indices refer
to the position in that batch. The CSV repeats this identification and
reports both local measurements and the pass flags. The centre flag
requires V+A and centroid agreement.

## Native method and call accounting

**33 requests** out of a 300-attempt ceiling on the approved account.
The existing empty studio needed no setup. All 33 FeatureScript evaluations
returned HTTP 200. No retries, translations, uploads, exports or usage
probes. The earlier three requests for the historical disputes are excluded.

- 23 evaluations for initial family batches, native shells and profile
  construction corrections. An early closed meridian failed to build.
  Joining its rational arc with the three straight sides fixed the profile.
- Two evaluations to align operation order and slot construction, one
  evaluation of the independent holdout.
- Three angular and three linear sweeps with 243 controls, plus one
  evaluation measuring the supports of 16 synthetic parts.

The private cache retains every submitted function, input, response and
attempt. Only synthetic numeric results and source templates are published.
For another offline input generation, run `onshape-referee/families.py`
in the existing fuzz Python environment. It writes grouped scripts to
`.referee/family-scripts/` using the final recipes. It never submits them.
The [public FeatureScript library](https://cad.onshape.com/FsDoc/library.html)
is the interface used throughout. No kernel internals were inspected.
The measurements characterize Onshape's end-to-end behavior. They cannot
separate feature handling, kernel decisions and mass integration.
