# OpenKernel benchmark laboratory

Static Vite + three.js site with eight genuine kernel meshes, a native parity
dashboard and an animated replay of measured build/mesh times.

```sh
cd demos
npm ci
npm run dev -- --port 5173
npm run build
DEMO_URL=http://127.0.0.1:5173 npm run verify
```

The verification command checks all routes, exact timing endpoints, reduced
motion and mobile overflow, and captures desktop/mobile screenshots. Run
`npm run record` for the 70-second 1920 × 1080 walkthrough in
`artifacts/openkernel-demo.webm`. Run `npm run review` for visual review captures. Browser
binaries can be installed with `npx playwright install chromium`.

## Evidence boundaries

- `scripts/data.py` extracts timing rows from BENCHMARKS.md, fresh suite counts
  from NOISE.md, and all 715 historical rows from parity-results.csv. Source
  snapshots and SHA-256 hashes are included in `public/data.json`.
- The eight mechanical parts have no matching native Onshape cache. Their
  Parasolid cells explicitly say “Not measured”. Numeric volume, area and
  centroid values are absent from the published mechanical tables, so these
  cells say “Not recorded”. Reported validation is described separately.
- Native measurements are inspectable in the parity dashboard. They are never
  attached to a mechanically similar but different gallery fixture.
- Green checks indicate actual cached flags or documented matching face counts.
  Mesh triangle counts and timings are not parity checks.
- The 97% native line is 191/197 calibrated self-agreement under the documented
  scale/rotation experiment, not a universal upper bound. Fresh first encounters,
  historical parity and later offline replays are explicitly separated.
- Fuzz totals are the scoped 960+150+336 builds and exchanges in the final
  BENCHMARKS.md section, not accumulated overlapping totals.
- Timings are historical local release medians, five samples after warm-up,
  including OCCT Python overhead. Animation is a scaled replay, not live timing.

## Regenerate

Run `python3 demos/scripts/data.py` from the repository root to refresh the
frozen numeric snapshot. Review changes before publishing different scores.

Run `python3 demos/scripts/export_meshes.py` to compile a temporary standalone
copy of the existing mechanical benchmark example and export mesh JSON. It
uses four compilation jobs, offline Cargo dependencies and a temporary target;
it does not edit kernel source or workspace configuration. All eight exported
triangle counts match the published benchmark counts. No generated mass or
timing values are used in the site's historical comparisons.

The exporter uses the existing native tessellator at 0.05 mm / 0.2 rad. A WASM
wrapper would require a separate supported browser API and target setup; this
static artifact uses the requested precomputed fallback. WebGL is required for
3D only. The entire UI is local with no font/CDN/service requests.

Routes are `#gallery`, `#parity` and `#race`. Reduced-motion preferences disable
autorotation and race transitions. Deploy `dist/` to a static host; set Vite's
`--base` when building for a subdirectory. No Onshape requests are made.

## Recorded delivery

The checked-in [walkthrough](artifacts/openkernel-demo.webm) was captured with
Playwright at 1920 × 1080. The [chapter list](artifacts/walkthrough.json) describes the recording.
The [verification record](artifacts/verification.json)
records the successful desktop and 390 px mobile run. Local development server
for this delivery: http://127.0.0.1:58317/.

## Cinematic edition

The launch hero uses a metallic PBR material, generated studio environment map,
soft shadow maps, edge outlines and desktop SSAO. Fonts are bundled locally;
license notices are in `public/licenses/`. Stages pause rendering offscreen and
dispose GPU resources when navigating. Mobile skips SSAO. Reduced motion turns
off automatic rotation, count-up animations and timed visual reveals.

Section view animates a display clipping plane; it does not compute a kernel
Boolean or generate a cap. The split-screen race reveals the same OpenKernel
mesh in both lanes against proportional recorded-time playback. Timers end at
the exact published medians. These are neither live builds nor measured feature
progress. The caption states this explicitly.

Design direction and evidence constraints are documented in `DESIGN.md`.

## Native geometry showcase

Seven new hero models are built by `scripts/showcase.rs` using the checked-out
OpenKernel modeling API. Run `python3 demos/scripts/showcase.py` to regenerate
compressed mesh assets and `public/showcase.json`. The reported timings are
single cold native release samples, separate from the historical comparison
benchmarks. All component topology checks and mesh closure checks must pass.
Assembly totals count overlapping bodies separately; they do not claim fused
solids or production-ready geometry. Read `KERNEL_HANDOFF.md` for unsupported
operations and deliberately omitted manufacturing details.

`node demos/scripts/review-showcase.mjs` checks all assets and screenshots the
seven selections; `node demos/scripts/record-showcase.mjs` records the new tour.
The H.264 conversion uses FFmpeg: `ffmpeg -i artifacts/openkernel-demo.webm
-c:v libx264 -crf 20 -preset medium -pix_fmt yuv420p -movflags +faststart
artifacts/openkernel-demo.mp4` (run from demos/).

Latest tour: [H.264 MP4](artifacts/openkernel-demo.mp4) and
[WebM](artifacts/openkernel-demo.webm), 79 seconds, 1920 × 1080 at 25 fps.
