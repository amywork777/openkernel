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

**Parasolid and ShapeKit are not measured here.** Blake Courter reports that
Parasolid makes the female case and ShapeKit the male one; neither kernel's
output is available to this project, brep-bench records no result for
either, and brep-bench has no teddy bear case. The columns above are
OpenKernel making each of the two solids those reports describe, checked
against the exact volume, not a comparison with either product.

OpenKernel takes only corners whose faces lie on three planes at right
angles (at any size, facing any way). A skew alternating corner is still
refused.

## The hard cases

The 64 cases of brep-bench's fillet category, each graded by the bench's own
measurer against its own exact volume and area (one part in a million). The
pictures are of the cases where the two kernels differ, and of every case
OpenKernel gets wrong; `results.json` has all 64.

| | pass | refused | wrong | other |
|---|---|---|---|---|
| OpenKernel before this work (133128d1) | 29 | 33 | 2 | |
| OpenKernel at 9cc912ff | 30 | 33 | 1 | |
| Open CASCADE 8.0.1 | 43 | 10 | 9 | 1 built unmeasured, 1 crashed |

The one case that moved is `round-swallowing-a-tiny-face`, wrong before and
exact now. `l-prism-convex-edges` is still wrong (volume 177.574 for
177.424): the corner where two rounds of one radius turn about a common
edge needs a torus with no hole, which the kernel does not have yet. Of the
33 refusals, 13 are cases the bench adapter has no constructor for. Open
CASCADE passes 20 cases that OpenKernel does not (13 the kernel refuses, 7
the adapter cannot build); OpenKernel passes 7 that Open CASCADE does not.

## Making it again

```sh
# 1. OpenKernel's teddy bear example.
python3 import-corpus/cargo_locked.py build --release -p openkernel-bench --example teddy_bear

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
changed between two runs.

| file | what it does |
|---|---|
| `make_demo.py` | runs both kernels on the teddy bear, measures, draws, films |
| `render.py` | reads and meshes STEP with Open CASCADE and draws it with numpy |
| `occt_teddy.py` | the teddy bear in Open CASCADE: six edges at once, and in two steps |
| `occt_check_step.py` | validity, volume, area and edge smoothness of a STEP file |
| `teddy_exact_volume.py` | the two exact volumes, without either kernel |
| `teddy_grid_volume.py` | a coarse third opinion on a voxel grid |
