# Sheets swept round closed paths: frozen baseline

Status: baseline only. No production source has changed.

At f31e5f77 `sweep_sheet` refuses every path that closes on itself. A gasket
lip, a bezel, a trim ring or the rolled edge of an opening therefore cannot be
made as one sheet from its path and its profile. The solid `sweep_along` already
accepts such paths; the sheet version does not.

## What can be done today

| Path | Present alternative | Measured |
| --- | --- | --- |
| circle | `revolved_sheet`, exact, one face and two rims | 16/16 records pass |
| other planar | two open halves, sewn | two faces, two artificial seams |
| non-planar | none found: the halves do not meet and sewing refuses them | 4/4 refused |

The halves of the non-planar path each restart from the same `x_axis`.
Continuing the first half's frame would join them in the middle, but not at the
start: the transported frame comes back 0.276 radians (15.8 degrees) out. A
closed sweep has to take that angle out on the way.

Lofting closed rails across the profile also gives a band, but the caller must
first construct those rails, so it is not an alternative from path and profile.

## Cases

`crates/bench/examples/closed_path_sheet_sweeps.rs` records every outcome and
does not fail on refusals. Two open profiles, a four-span cubic S and a rational
quarter arc, go round a circle, an ellipse, a C2 spline, a rounded rectangle and
a non-planar C2 spline; the ellipse also carries twist and scale laws that
return with value and slope. Each runs in four frames that pair scale (.01 or
1), path direction and an oblique rigid pose. That is 44 targets.

Controls: 144 open parts of the same rings (halves, or each line and arc of the
rounded rectangle) and 8 exact revolutions. Four more cases have no smooth ring
and must stay refused: corners, a bend tighter than the profile's reach, a twist
and a scale that do not return.

## Referee

`referee.py` uses constants, NumPy and SciPy only. Planar rings have a closed
form. The non-planar ring integrates the rotation-minimizing frame as an ODE and
removes its closing angle in proportion to the path parameter, the rule the
solid sweep already uses. Circular areas agree with Pappus's theorem. The
original OCCT settings and budgets are unchanged: OCP 7.7.2.0,
`BRepGProp.SurfaceProperties_s(shape,props,1e-12,False)`, relative area 1e-7,
position 1e-6, native position 1e-9. A new check holds unit normals to 1e-5.

`selftest.py` shows that the target gate can pass: rings built by original OCCT
are accepted (circle, ellipse, spline and nine-face rounded rectangle), and six
wrong ones are refused. The non-planar gate has no such positive example.

## Baseline result

Each case is judged as AP214 and AP242, so records are twice the cases.

| Group | Passed |
| --- | --- |
| targets | 0/88, all refused as "needs an open path" |
| open parts | 288/288 |
| exact revolutions | 16/16 |
| rounded path swept in halves, measured only | 8/16 |

Largest control errors: OCCT area 8.8e-11, position 3.9e-11, normal 1.2e-8.
Original OCCT also builds all 16 planar rings itself (`occt_pipes`). Of the four
must-refuse cases only the corners are refused for their own reason today; the
other three are refused merely because the path is closed.

Dense samples are not whole-surface proofs. OCCT reads STEP only; XT is checked
by the native reader.

## Found on the way, not changed

- **Curvature jumps.** An open sweep across the line and arc joins of the rounded
  rectangle is accurate natively, but its C2 cubic fit needs about 1,700 to 1,800
  controls with spans near 1e-10. With the arc profile, original OCCT then
  integrates 5e-6 away from the area. Hence the control by smooth pieces.
- **Sliver spans.** An end one rounding away from a path knot leaves a span of
  4e-16 whose tangent runs backwards, and the sweep is still accepted. The files
  are in `survey/sliver-end/`. The fixture ends its pieces on exact knots.
- **Referee limit.** On the S profile held in a single span, the unchanged OCCT
  rule settles 1.4e-5 away while reporting an error below 1e-12. The same curve
  in four spans agrees to 1e-9 or better, so the fixture stores it that way.

## Other candidates surveyed

`survey/` holds the one-off probe and its log.

| Candidate | Outcome |
| --- | --- |
| closed sections through independent rails (shaped ducts, bottles) | refused; a distinct gap, the suggested next one |
| network, one rational family with arcs of different angles | already accepted |
| network, both families rational, unlike weights in one | refused; close to the last milestone |
| four-sided patch with unlike arcs | already accepted |
