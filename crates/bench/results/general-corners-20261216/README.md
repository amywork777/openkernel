# General corner and imported Boolean controls

Offline, clean-room work. No Onshape calls or calibration changes. Exact mode
remains the default. These are native robustness checks, not Parasolid parity.

## Native changes

An individual rolling strip can stop on an ordered fan of faces at a non-simple
vertex. The strip is partitioned where adjacent stopping roots meet; each stop
gets its own trim and contact vertices. The existing single-stop insertion path
is retained. Outer contacts remain inside their old edges; intermediate edges
may extend but cannot pass the opposite endpoint or reverse. Attribute split
policies and groups follow the new contacts.

Convex closed spherical/cylindrical networks can split their inward offset core.
Finite cylinder construction caps lie outside the source size box. Every
retained face must match an original offset support; artificial caps, missing
supports, collapsed cores and unsupported arrangements are rejected. Original
analytic supports are restored before rolling strips and tangent caps are made.

Boolean loop tracing no longer needs a surface normal to choose an already
unique successor at a singular vertex with one or two departures. Branching
singular junctions retain their existing rejection. Original cone/spline tracing
controls fail before and pass after across scale, pose, seam and two-branch cuts.

## Coverage and evidence

- `general_corners` has 42 construction/ownership controls: 24 mixed four-way single-edge
  rolls, one variable-radius/metadata control, 15 non-spherical split cores, and two General-body attachment controls.
  Checks include valid topology, closed meshes, support residuals, tangent
  contacts, mass bounds and ownership propagation. Shared isolated-vertex
  ownership is rejected without a panic; unrelated isolated vertices survive.
  `attachment-before.log` / `attachment-after.log` preserve the regression.
- Five split solids pass XT comparison and STEP readback. The local OCCT referee (OCP 8.0.1.1) accepts
  all five; largest relative volume difference is approximately 2.4e-8.
- `pole-before.log` / `pole-after.log` record the original tracing regression;
  its test covers 12 combinations. Earlier exploratory full-Boolean cone probes
  encountered a separate surface-intersection singularity and are retained in
  the ignored diagnostic cache, not counted as this regression.
- `import-plan.json` fixes 12 files selected with seed 2026121604 from the sorted
  512-file manifest, before outcomes. Each uses the first placed solid after
  native healing at the existing 1e-7 m budget, two offset tools and three Boolean
  operations: **72 operations**, not all bodies or all 512 files. No replacements.
- Corrected baseline: **58/72** accepted. Pole-traversal candidate: **61/72**,
  three gains and zero losses, all 72 attempted on all 12 selected files. All
  three gains concern a previously rejected pole-seam body cut by the block.
- Acceptance means native topology validation and finite volume within Boolean
  volume bounds. Empty intersection/difference is a valid zero-volume outcome.
  This is not an independent accuracy proof for each Boolean result.
- `import-setup-v1.json` preserves the initial probe's limitations: 50 normal
  successes, two valid Empty returns reported as errors, and six assembly cases
  blocked by missing traversal in that probe. The corrected probe preserves the
  same seed, IDs, tools, 72 denominator, repair budget and mass-bound policy.

The raw corpus stays in the import owner's ignored cache; only file hashes,
source/terms metadata and receipts are committed. Frozen local executables and
all raw diagnostics are under `.referee/{general-corners,import-booleans}/`.

## Remaining failures

Whole mixed four-way networks remain unsupported. The experimental staging path
was not enabled: a 3+1 fan misses endpoint-section agreement on a bounded fitted
junction; two balanced 2+2 networks exceed the 60 s diagnostic limit during the
second roll. The new single-strip path also rejects cases that would consume a
stopping face or require unsupported neighbouring curve extension.

One six-cylinder inward-core construction still fails with an intersection
singularity. Five successful exchange examples do not imply support for every
quadric combination. Cones, tori and arbitrary spline split cores remain outside
this extension. Two unrounded mixed-support discovery bodies also expose the
existing XT "missing curve support" limitation; their rounded outputs exchange.

The cached Boolean candidate leaves **11/72** failures: two tolerant-edge
reconstruction failures and nine intersection singularities across three files.
No tolerance or score threshold was relaxed to hide them.

## Reproduction

Use the shared Cargo lock and four build jobs, with more than 10 GiB free:

```sh
python3 import-corpus/cargo_locked.py test --release -p openkernel-model --test general_corners
python3 import-corpus/cargo_locked.py test --release -p openkernel-model --lib singular_spline_seams
```

The exact diagnostic probe sources and runner are included. The included `import-Cargo.toml` and `general-Cargo.toml` reproduce their
temporary packages, with the matching `*-probe.rs` as `src/main.rs`. They
depend only on this repository's math, geom, topo, model, STEP and XT crates. The recorded runner uses the Mac's existing import-cache path;
change that path for another machine without changing the frozen selection.
The final integrated replay retains **61/72**, with three gains and no losses.
All five successful STEP files are byte-identical to the independently checked
exports, so the OCCT checks were not repeated or counted as fresh measurements.
Formatting, default/all-feature strict Clippy and **993 workspace tests** pass
with no failures or ignored tests. Source commits, file hashes, executable pins,
coverage and receipts are recorded in `validation.json` and `validation.log`.
