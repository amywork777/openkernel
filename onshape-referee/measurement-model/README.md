# Offline measurement hypotheses on the seen 128

No vendor implementation is assumed or reproduced. This experiment tests
whether generic mesh integration residuals and surface-class contributions
predict the cached Onshape readings. Only the measured subset is used; the
remaining 134 cases are neither generated nor evaluated. Frozen scores and
calibration remain unchanged. These are fitted development diagnostics, not
fresh parity results or proof of a vendor's internal algorithm.

The reference measurement is the existing ParasolidCompat estimate. Existing
cylindrical-span estimates take precedence; a new correction is applied only
when estimated_spans is zero. Exact mode stays analytic. Geometry, Boolean
policy, exchange and physical mass integrals are unchanged.

## Features and validation

`build_features.py` compiles a separate diagnostic executable with the shared
Cargo lock, four jobs and >10 GiB free; `capture_features.py` replays only the
128 selected identities. Mesh chord is cbrt(analytic volume)/1000, normal
angle 0.16 rad. Signed tetrahedra about the analytic centroid provide mesh
volume and first moments; triangle areas provide mesh area. Contributions
are also separated into planes, cylinders, cones, spheres and other supports.
Predictor inputs contain no generator names, seeds, case indices or native values.

Three hypotheses are evaluated in `fit.py`: mesh residuals alone (three
coefficients), surface contributions alone, and both. Volume/area targets are
relative native-minus-baseline errors; centroid target is a vector error.
Centroid coefficients are scalar per geometric vector, not independent
world-axis regressors. Ridge regularization is fixed at 1% after RMS feature
normalization. SHA256(generator name) mod 5 groups entire generators into
folds: no case from a withheld generator trains that fold. Generator names
are used for validation partitioning only, never as prediction features.

| Model | Fitted strict/calibrated | Generator-held-out strict/calibrated |
|---|---:|---:|
| Existing estimate | 94/128, 121/128 | 94/128, 121/128 |
| Mesh residual | 94/128, 122/128 | 93/128, 118/128 |
| Surface contributions | 84/128, 120/128 | 79/128, 111/128 |
| Both | 87/128, 121/128 | 80/128, 113/128 |

The mesh candidate's all-seen coefficients are volume=5.152650104798018e-6,
area=1.0241497267031789e-5, centroid=-3.6140329379832905e-6. It gains two fitted
calibrated passes and loses one, a net gain of one; grouped validation gains
none and loses three. It fails the generalization check. None is promoted to the
default estimator. The evidence does not identify Onshape's internal accuracy
settings or establish that its centroid is mesh-based. The 134-case holdout
is **not recommended for this candidate**.

The explicit experimental Rust API is:

```rust
use openkernel_model::{BooleanMode, MeshMeasurementModel};
let model = MeshMeasurementModel {
    volume: 5.152650104798018e-6,
    area: 1.0241497267031789e-5,
    centroid: -3.6140329379832905e-6,
};
// Explicit experiment only; coefficients are not built-in defaults.
let reading = BooleanMode::ParasolidCompat.measure_with_mesh(&body, model)?;
```

`measure()` remains unchanged. `BooleanMode::Exact.measure_with_mesh` still
returns analytic values. Mesh failure, invalid coefficients and nonphysical
results produce errors; the implementation does not silently claim success.

## Boundary target mismatch

The frozen forward query measures distance to bounded native faces. The
reverse query measures local surfaces, trims **and stored tolerant vertices**.
Those are different targets on a tolerant B-rep. The two offending probes
are rounded copies of native sampled vertices (49 and 60 pm separation),
which lie between their incident face traces. Excluding stored tolerant
vertices locally gives:

| Case | Cached native face distance | Local trim distance |
|---|---:|---:|
| fuse, 104729 stress | 6.675140702729702e-7 m | 6.675140686553469e-7 m |
| fuse, 130363 stress | 2.2944069041079288e-7 m | 2.2944069041079476e-7 m |

`Probe::nearest_trim` exposes the surface/trim query without stored tolerant
vertex candidates. Existing `nearest` retains its topological-boundary
semantics. Tests cover the distinction at several scales within the existing
tolerance policy. This explains the observed aggregate residuals without a
geometry adjustment. It does not certify full boundary equality, change the
frozen 126/128 boundary score or retroactively remove those two misses.

## Evidence

- features-01.json: identities, frozen reference values and geometric features.
- fits-01.json: coefficients, all fitted and grouped-validation predictions.
- changes-01.json: individual calibrated gains and regressions, all retained.
- boundary-01.json: all 16 probes per case and cached-point correspondence.
- api-verification-02.json: compiled Rust API replay against the prototype.

Run from the repository root with the local OCCT/numpy environment:
`.referee/venv/bin/python -B onshape-referee/measurement-model/fit.py`.
The fit writes its result under `.referee/measurement-model/`; it makes no
network requests. No case-specific correction, calibration relaxation or
selection change was used.
