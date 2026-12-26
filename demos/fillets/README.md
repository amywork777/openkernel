# Fillet demo: the teddy bear, and the hard cases

Side-by-side pictures and a short film of OpenKernel and Open CASCADE
rounding the same edges, with every number measured from the STEP file
each kernel wrote.

## The teddy bear

Blake Courter's round test (GrabCAD, "Teddy Bear Collection", 2012): a cube
of side 2 with a square bar 2 long along each axis, and a round of radius 1
on the six edges at the vertex where the bars meet. Three of those edges are
convex and three concave, alternately, so no ball touches all six faces and
a kernel has to let one family win. Rounding the convex edges first leaves a
hollow part of a sphere in the middle ("female"); filling the concave edges
first leaves a raised one ("male").

| | faces | valid solid | volume | worst kink at a smooth edge |
|---|---|---|---|---|
| exact, convex first | | | 31.658983701650 | |
| exact, concave first | | | 32.341016298350 | |
| OpenKernel `blend_edges` (convex first) | 22 | yes | 31.6589837017 | 1.2e-6° |
| OpenKernel `blend_edges_ordered(.., ConcaveFirst)` | 22 | yes | 32.3410162983 | 1.2e-6° |
| Open CASCADE 8.0.1, six edges at once | 19 | yes | 31.99999638 | 0.30° |
| Open CASCADE 8.0.1, one family then the other | | refused, both orders | | |
| OpenKernel before this work (133128d1) | | refused | | |

The exact volumes are worked out by hand and by quadrature in
`teddy_exact_volume.py`, which shares nothing with either kernel. Open
CASCADE's one answer is a single patch over the vertex that is neither of
the two rolling-ball solids, and its faces meet 0.3° out of tangent.

**Parasolid, measured through Onshape** (24 December 2026, eight API calls
on a public document of synthetic geometry; `onshape_teddy.py` builds the
input and measures the export, `onshape_teddy_live.py` is the run as made):

| | faces | valid solid | volume | worst kink at a smooth edge |
|---|---|---|---|---|
| Parasolid, six edges at once | 22 | yes | 31.658983874 | 1.9e-6° |
| Parasolid, the three convex edges alone | | refused | | |
| Parasolid, the three concave edges alone | | refused | | |

Rounding all six at once Parasolid makes the hollow, convex-first solid, to
5 parts in a thousand million of the exact volume, as measured from its STEP
export by the same Open CASCADE measurer as every other row. Onshape refused
a fillet of either family alone (feature status ERROR, no reason given), so
neither two-step order reached its second step; the raised, concave-first
solid was not obtained from Parasolid. ShapeKit is not measured.

OpenKernel takes corners whose faces lie on three planes, at any size and
facing any way. The planes need not be square to each other, but where two
of the rounds made first would cross at 60 degrees or less the corner is
refused: the ball's strip between them would fold over itself. Corners on
more than three planes are refused.

## The hard cases

The 64 cases of brep-bench's fillet category, each graded by the bench's own
measurer against its own exact volume and area (one part in a million). The
pictures are of the cases where the two kernels differ, and of every case
OpenKernel gets wrong; `results.json` has all 64.

| | pass | refused | wrong | other |
|---|---|---|---|---|
| OpenKernel before this work (133128d1) | 29 | 33 | 2 | |
| OpenKernel at 9cc912ff | 30 | 33 | 1 | |
| OpenKernel at ceb90c4b | 31 | 33 | 0 | |
| OpenKernel at a2956f5f | 34 | 30 | 0 | |
| OpenKernel at 53abf2ce | 46 | 18 | 0 | |
| OpenKernel at a92783eb | 49 | 15 | 0 | |
| OpenKernel at f0abb5ca | 50 | 14 | 0 | |
| Open CASCADE 8.0.1 | 43 | 10 | 9 | 1 built unmeasured, 1 crashed |

These rows are the bench's own adapter for OpenKernel, unchanged.
Twenty-one cases moved and none was lost. Every STEP file of a case that
passed at an earlier commit comes out the same, byte for byte, at each
later one, but for five at f0abb5ca: `box-all-edges`,
`l-prism-convex-edges`, `notched-cube-inside-corner` and the two
`pocket-floor-round-as-tight-as-its-corners` cases have corners that are
an eighth of a ball, which the STEP writer now writes from the ball's
pole again (cf2c4373, not this work's). The measurer reads the same
volume and area from each, to the last digit.

**With constructors the bench's adapter does not have** (a second
adapter kept beside the official one in a private copy of the bench, not
part of brep-bench and not the number above): 63 pass, 1 refused, 0
wrong at f0abb5ca. The thirteen more are cases the bench's adapter
answers with "not yet implemented in this adapter". Twelve ask for a
round whose section is not a circle or whose radius changes along the
edge: `conic-edge`, `g2-edge`, `elliptic-section-cylinder-rim`,
`parabolic-cylinder-rim`, `polynomial-round-with-zero-end-curvature`,
`spherical-octant-variable-round`, the five `variable-radius-*` cases
and `pocket-floor-round-eased-through-tighter-corners`, a round whose
radius is given at points along a run of edges and eased between them.
The thirteenth, `nurbs-cylinder-rim`, is an ordinary round on a
cylinder whose side is one rational spline face. Each is built by the
kernel's own blend and graded by the same measurer against the same
exact volume and area; the rows the official adapter passes are the same
in both runs.

- `round-swallowing-a-tiny-face`, wrong before: one round now takes both
  edges of a strip too narrow for the ball.
- `l-prism-convex-edges`, wrong before (volume 177.574 for 177.42389):
  where two rounds meet at the end of an edge left sharp, the ball swings
  about that edge and sweeps part of a torus with no hole. Open CASCADE
  mitres that corner (177.383), which the bench also marks wrong.
- `drafted-boss-root-rounded`, `drafted-boss-top-rim-rounded` and
  `drafted-pocket-floor-rounded`, refused before: a run of blends now goes
  round the conical corners of a drafted wall.
- `sliver-strip` and `rib-end-rounded-a-hair-under-half-its-width`,
  refused before: two rounds that leave a strip a ten-thousandth wide
  between them. The Boolean now tells apart pieces that leave a vertex
  tangent to each other however short the piece beside them.
- `frame-rim-lobe-into-reverse-arc`, `lobed-plate-rims` and
  `plate-rim-over-a-blended-lug`, refused before: a run of blends goes
  round arcs of half a turn and more, and back through a reverse arc.
- `pocket-floor-round-as-tight-as-its-corners` and
  `l-pocket-floor-round-as-tight-as-its-corners`, refused before: where
  the round is as tight as the corner it runs through, the ball turns in
  place and the corner is part of a sphere.
- `corner-cut-block-every-edge-rounded` and its two neighbours,
  `tapered-block-every-edge-rounded-past-its-top` and `plate-full-round`,
  refused before: every edge of a convex solid with flat faces is rounded
  as the solid shrunk by the radius and grown again, so a face too small
  for the ball leaves none and a plate two radii thick gets a full round.
- `nearly-flat-ridge`, refused before: a ridge half a degree from flat,
  rounded to a radius eighteen times the block. The fault was in the
  Boolean, which told which side of an outline a point was on from the
  outline's chords.
- `half-round-groove-knife-edges`, refused before: the edges where a
  wall runs tangent into a groove, the faces a half turn apart, were
  taken for smooth. Open CASCADE refuses these.
- `bezier-dome-one-edge`, refused before: the sides at the ends of the
  edge lean against it, so the last of the round is made by balls that
  rest on the freeform top past its border. Volume and area agree with
  the bench's to five and one parts in a million million; Open CASCADE's
  area is out by two parts in a million, which the bench marks wrong.
- `vane-on-a-spherical-crown`, refused before: the sections of a round
  between parallel planes are laid only where the edge crosses them all,
  so a vane that runs out over a crown is rounded as far as it goes.

Of the 14 refusals, 13 are cases the bench adapter has no constructor
for, and one (`drafted-cross-inside-corners-run-into-its-rounds`, which
has no settled answer in the bench) the kernel refuses: two of its
surfaces touch along the curve where they would meet. Open CASCADE
passes 7 cases that OpenKernel does not, all of them ones the adapter
cannot build; OpenKernel passes 14 that Open CASCADE does not (10 it
refuses, 3 it gets wrong, 1 it crashes on); 36 pass in both. With the
further constructors Open CASCADE passes none that OpenKernel does not,
and OpenKernel passes 20 that Open CASCADE does not (10 refused, 9
wrong, 1 crashed). The one left is the drafted cross.

Rounds with other sections (`BlendSection`: a conic, an ellipse, one
that leaves each face with no curvature, a Bezier curve given by its
points) and rounds whose radius changes along the edge are in the
kernel and in the Python module as `blend`, `tapered_fillet`,
`variable_fillet` and `eased_fillet`. Two rounds with curved sections
that share a face cut each other where they meet. A third at the corner
of the three edges is refused: the curve where it crosses each of the
others ends at a point where the two surfaces are tangent, at the edge
of its own face, and the kernel does not yet follow a curve to such a
point closely enough to cut along it.

One wrong answer that the bench has no case for was found and fixed on
the way. The round of a pocket's wall over a floor thinner than twice the
radius added material under the floor and handed the body back with no
error (a floor 6 thick, corners of radius 8, a round of 4: volume too
large by 3812). It was in the kernel before this work. The tool now stops
half way to whatever lies behind the faces, and a blend whose tool shows
in the result is refused (`crates/model/tests/blend_plan.rs`).

A second kind turned up while knife edges were being made to work: two
rounds larger than the groove between them, or a ball that touches the
wall below the block, cut a creased solid with no error. It was never in
a commit. The ball of a straight edge's tool must rest on the body
somewhere along the edge, and those are refused
(`crates/model/tests/blend_knife.rs`, `blend_rest.rs`).

## Making it again

```sh
# 1. OpenKernel's teddy bear example.
python3 import-corpus/cargo_locked.py build --release -p openkernel-bench --example teddy_bear

#    The L-shaped prism alone, at any scale, with its exact volume and area:
python3 import-corpus/cargo_locked.py run --release -p openkernel-bench --example l_prism -- OUT_DIR

# 2. The film needs an ffmpeg; any will do. One way to get one:
python3 -m pip install --target /tmp/video-tools imageio-ffmpeg

# 3. Pictures, film and results.json. The referee's Python has Open CASCADE
#    (cadquery-ocp 8.0.1.1.0) and numpy and needs nothing else.
.referee/venv/bin/python -B demos/fillets/make_demo.py \
    --probe target/release/examples/teddy_bear \
    --bench RESULTS_DIR \
    --ffmpeg /tmp/video-tools/imageio_ffmpeg/binaries/ffmpeg-* \
    --out OUT_DIR
```

`RESULTS_DIR` is a run of the fillet category of
[brep-bench](https://github.com/bmander/brep-bench) for both kernels: the
harness's rows as `fillet-baseline.json` and each kernel's STEP files under
`artifacts/<kernel>/`. Leave `--bench` out to make the teddy bear alone.
Add `--before EARLIER_RESULTS_DIR` for a sheet of the cases whose outcome
changed between two runs. Add `--parasolid STEP_FILE` for a fourth teddy bear
column measured from a STEP file exported from Parasolid.

| file | what it does |
|---|---|
| `make_demo.py` | runs both kernels on the teddy bear, measures, draws, films |
| `render.py` | reads and meshes STEP with Open CASCADE and draws it with numpy |
| `occt_teddy.py` | the teddy bear in Open CASCADE: six edges at once, and in two steps |
| `occt_check_step.py` | validity, volume, area and edge smoothness of a STEP file |
| `teddy_exact_volume.py` | the two exact volumes, without either kernel |
| `teddy_grid_volume.py` | a coarse third opinion on a voxel grid |
| `onshape_teddy.py` | the teddy bear through Onshape: builds the input, plans the calls, measures the export |
| `onshape_teddy_live.py` | the Onshape run of 24 December 2026 as it was made (needs an API key in the environment) |
