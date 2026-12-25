# CAD workflows

Parts built step by step the way people build them, on OpenKernel and on Open
CASCADE (OCCT), and measured by the same independent referee. The S-curve
suite was suggested by a CAD user. The `housing` family is a user's
part from [issue #1](https://github.com/amywork777/openkernel/issues/1).

Nothing here comes from Parasolid: no Onshape calls were made.

## How a case is graded

Every part has an exact volume and area, worked out by formula or by a
one-dimensional integral and not by either kernel. Each kernel's solid goes
through a STEP file, and OCCT reads it back with the repository's own
integrator (`onshape-referee/occt_mass.py`, unchanged). A case is

- **pass**: one valid closed solid, volume and area both within 1e-6
  (relative), and no crease over 0.1 degrees where the part should be smooth;
- **wrong**: a solid came out and is not that;
- **refused**: an error and no solid;
- **timeout**: over 90 seconds.

The number of faces is recorded and not graded, as kernels may split faces
differently. No tolerance and no part of the referee was changed to make a
case pass. The first results, from before any fix, are kept in the tables, and
every case that failed in any run is listed in
[tests/workflows/results-2026-12-24.md](tests/workflows/results-2026-12-24.md).

One corner has two right answers. Where two rounded edges meet at a sharp
edge that bends the other way, as inside an L, the rounds can run on until
they cross, or the ball can swing about the sharp edge. OCCT does the first,
and Parasolid offers either as a setting. Both are accepted, each against its
own exact volume. That second answer was added to 24 cases after the first
runs, when OpenKernel began to swing at some of these corners.

The referee is OCCT, so its validity check can favour OCCT, or count against
either kernel where a shape is at its limit.

## Results

`Main` is OpenKernel before this work (133128d1), `Now` is with the fixes
below, and OCCT is 8.0.1.1. All were run on 2026-12-24.

### The S-curve

A spline with a straight line tangent at each end, rounded in the sketch or
on the solid, and extruded.

| family | cases | Main | Now | OCCT |
|---|---|---|---|---|
| extrude | 105 | 21 (84 refused) | 105 | 84 (21 refused) |
| uprights | 42 | 40 (2 refused) | 42 | 42 |
| rim | 248 | 0 (248 refused) | 248 | 248 |
| ball | 21 | 0 (21 refused) | 21 | 21 |
| chain | 38 | 0 (38 refused) | 38 | 38 |
| toolarge | 21 | 21 | 21 | 21 |
| **all** | 475 | **82 (393 refused)** | **475** | **454 (21 refused)** |

### Classic workflows

| family | cases | Main | Now | OCCT |
|---|---|---|---|---|
| shell | 25 | 6 (19 refused) | 25 | 12 (13 refused) |
| holes | 28 | 21 (4 refused, 3 wrong) | 26 (2 wrong) | 16 (8 refused, 4 wrong) |
| consume | 21 | 16 (5 refused) | 20 (1 refused) | 14 (7 refused) |
| chamfer | 11 | 11 | 11 | 10 (1 refused) |
| boss | 36 | 13 (17 refused, 6 wrong) | 36 | 36 |
| touch | 29 | 29 | 29 | 29 |
| offset | 8 | 0 (8 refused) | 8 | 0 (8 wrong) |
| spin | 21 | 21 | 21 | 21 |
| bend | 36 | 30 (6 refused) | 30 (6 refused) | 36 |
| vary | 6 | 6 | 6 | 6 |
| thread | 10 | 0 (10 refused) | 0 (6 refused, 4 timeout) | 4 (6 wrong) |
| housing | 80 | 28 (35 refused, 17 wrong) | 76 (2 refused, 2 wrong) | 79 (1 wrong) |
| corner | 68 | 9 (14 refused, 45 wrong) | 68 | 68 |
| lean | 56 | 4 (1 refused, 51 wrong) | 54 (2 refused) | 56 |
| **all** | 435 | **194 (119 refused, 122 wrong)** | **410 (17 refused, 4 timeout, 4 wrong)** | **387 (29 refused, 19 wrong)** |

OpenKernel had no way to round a sketch's corners, which many of these start
with. So that `Main` shows more than that, its classic run has the new sketch
rounding added and nothing else. The S-curve run has not.

The `corner` and `lean` families were written after those faults had been
found here, so they show the faults and not how often a part meets one.

## What was fixed

All of these are general changes to the kernel. None looks at a case. `Now`
also holds the fillet work merged from a92783eb, which was done alongside and
brought the swing, among other things.

- **Sketch corners** can be rounded where a line meets a spline or an arc
  (`Profile::round_corners`).
- **Rims of flat faces** are rounded whatever they are made of, splines too,
  with square or evenly drafted walls.
- **Thin rounds round wide corners** came out wrong with no error. The tool's
  torus face was turned inside out, because its sense was read at a point
  that lies nearer to the far side of the tube.
- **Corners whose upright edge stays sharp**, as at the foot of a square boss
  or inside an L: each round or chamfer stopped square at the corner and left
  a notch, with no error. Chamfers now run on until they meet, and so do
  rounds, with one exception: at a single such corner between straight edges,
  with the upright square to the face, the ball swings about the upright. An earlier version
  of this suite left out the sharp boss with a foot round; those cases are in
  now, and the `corner` family was added for them.
- **Rounds and chamfers that end at a drafted face** ended square to their
  edge instead. Inside a corner that left a gap before a wall leaning away,
  and on an open end the fill stuck out past the face, both with no error.
  A straight one now ends in the plane of the face it meets, and two between
  walls that lean by different angles run on until they meet. The `lean`
  family was added for this.
- **Faces that only touch** no longer stop a Boolean when one has an arc in
  its outline, and are no longer taken to touch when they cross.
- **A torus cut through its axis** gives circles, and STEP can write a curve
  whose first surface has since been cut away.
- **Edges that leave a vertex nearly alike** are told apart further out.
- **Shell and offset** take out rounds that are left no radius, and move a
  face into or past a round.
- **An edge that holes have cut apart** is rounded as one.
- **One edge of a smooth run beside a hollow arc** can be rounded by itself.
  OCCT always rounds the whole run, so this is tested in Rust and not here.
- **A long helix** can be swept to within its tolerance.

Two assertions in `crates/model/tests/offset.rs` changed. They expected an
offset past a round to be refused, and now check the exact solid it makes.

## What still fails, and what the numbers do not show

- **Threads.** All ten fail. The coil itself is swept, but cutting or adding
  it takes too long or leaves cut edges that do not close.
- **A torus that touches a cylinder at exactly one point**
  (`housing-ring-*-gap0`, item 3 of the issue) is refused. The curve where
  they meet crosses itself there. With the torus moved by 0.001 one way it
  passes. Moved the other way (`gap0.001`) the solid is made as it always
  was, but the referee's integrator does not converge on it, so it counts as
  wrong. A second measurer puts its volume within 1e-6 of the exact one.
- **Bends with the outside rounded first.** Where the outside radius is large
  for the sheet, that round reaches past the inner edge, and the next step
  has no edge to pick. Inside first, all of them pass.
- **Holes that touch a round at one point** (`holes-touch-in-r6.0`) have the
  right volume and area, but OCCT's check calls the face's outlines crossing
  where they meet. They count as wrong.
- **`consume-pill-1-1`**: a round as large as the half circles at the ends of
  a slot is refused.
- **Impossible sketches.** The 21 `toolarge` S-curves ask for more than fits,
  and pass by being refused. The first OpenKernel run refused nearly
  everything, so its 21 there mean nothing.
- **OCCT's `offset` row** says little about OCCT. It has no one call for
  moving a face past a round, and the calls used here may not be the best way.
- **Rounds between walls that lean differently** are refused at some small
  radii. The curve where two of them cross only grazes the edge it ends at,
  and the Boolean finds two ends 1e-7 apart there.
- **A spline that ends at a sharp inward corner** cannot be run on past its
  end, so a round or chamfer there is refused.
- **The two kinds of round corner** described above are not a choice yet.
  Which one a corner gets depends on whether its upright is square to the face
  and its edges are straight, so one part can have both.
- **Arcs that end at a drafted wall** still end square to their edge.
- **Not covered:** a loft from a rectangle to a circle and then a shell.

## Running it

```
python tests/workflows/classic_cases.py --check
cargo build --release -p openkernel-step --example workflows
python -B tests/workflows/run.py classic --out DIR --probe target/release/examples/workflows
python -B tests/workflows/run.py classic --out DIR --kernel occt
python tests/workflows/table.py NAME=DIR/classic-openkernel.json OCCT=DIR/classic-occt.json
```

Use `s-curve` in place of `classic` for the other suite. The Python needs
`cadquery-ocp`, as the referee does.
