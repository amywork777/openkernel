# Closed-path sheet sweeps: prerequisites before any production change

A supplement to `closed-path-sheet-sweeps-20261223`. That gate, its files and
its results are unchanged and still pinned by its own `freeze.json`. Everything
here is an additional requirement. No production source has changed, and the
kernel still refuses every closed path.

## 1. Non-planar reference: established

`nonplanar.py` builds the frozen non-planar rings without the frozen referee's
ODE. The frame is the Frenet frame turned back by a quadrature of torsion; the
ring is an original OCCT B-spline face through the exact rails of the profile's
control points. The STEP files then go through the frozen gate as it is.

| Check | Result |
| --- | --- |
| closing angle, torsion against ODE | -0.27627 rad both ways round, within 2e-14 |
| rings accepted: two profiles, four frames, AP214 and AP242 | 16/16 |
| wrong rings refused | 56/56 |

The wrong rings leave the closing angle in, take it out twice, spread it by arc
length or smoothly, run the other way, use OCCT's own corrected-Frenet pipe, or
sit 1e-5 away. Several have nearly the right area: spreading by length changes
the S ring's area by only 2e-9. Position and normals tell them apart, not area.
OCCT's corrected-Frenet S ring is refused as an invalid shape, not for its rule.

Limits. Spreading the closing angle in proportion to the path parameter is a
definition that both references share, not something they prove. OCCT's own
sweep modes do not provide this ring. The solid `sweep_along` documents the same
rule, but refuses this path at 1e-9, 1e-7 and 1e-6 in both directions, so it is
a precedent for the rule and not evidence on this geometry. The native samples
and areas given to the frozen gate here are synthetic. They exercise the gate
and are never agreement with the kernel. The same holds for the frozen
`selftest.py`.

## 2. Rounded paths: a stronger gate

The frozen gate measures only area, rims, validity and position for a whole
rounded ring. Its README's normal check, 1e-5, does not reach that branch, and
neither does the native position check. `rounded.py` (version 1) adds, for
original OCCT and for the kernel's own bodies alike:

- every face: positions, oriented normals, the full width of the profile, and
  one line or one arc only, so no face may cross a curvature jump;
- every edge: on the ring, used once or used twice in opposite directions by two
  faces, and every line-to-arc joint present once;
- two closed rims, one on each end of the profile, each turning once and in the
  direction that keeps the face on its left;
- each of the eight pieces covered exactly once, the total area, and with OCCT
  the area of each piece.

Budgets are the frozen ones: area 1e-7, position 1e-6 for OCCT and 1e-9 for the
kernel, normal 1e-5. Floating-point faults and warnings are errors.

| Group | As expected |
| --- | --- |
| kernel rings of nine swept and sewn pieces: accepted | 48/48 |
| kernel rings of two halves crossing the joints: refused | 24/24 |
| rings of exact faces, built and sewn by original OCCT: accepted | 16/16 |
| OCCT's own pipe, arc profile: accepted | 8/8 |
| OCCT's own pipe, S profile: area **missed**, 4.1e-6 | 0/8 |
| wrong OCCT rings, one or all faces reversed among them: refused | 44/44 |
| real kernel records with one fault put in: refused | 56/56 |
| whole rings from `sweep_sheet`: still refused by the kernel | 0/8 |

The nine-piece rings are real native bodies, read back natively from AP214,
AP242 and XT. They also show that a caller who knows the joints can build a
rounded ring today with nine sweeps and a sewing. The gap there is one call, not
an impossible shape. The altered records test the gate, not the kernel.

The S-profile pipe is an original OCCT miss of the unchanged area rule. The
rings of exact faces are different artifacts and do not turn it into a pass.

## 3. Between the samples

The frozen gate samples at multiples of 1/64, which can be the very points a
spline fit goes through. The first version of the rounded gate had the same
fault and reported 4e-15. This supplement samples elsewhere. `offgrid.py` reads
the 144 frozen control files, checked against their pins, at other parameters:
all pass; the largest position error is 7.1e-11 instead of 3.9e-11.

## 4. Original misses

`originals.json` lists every missed record and hashes its STEP, XT and sample
files, read back from the raw archive that the frozen `freeze.json` pins.

| Original artifacts | Records | Original error | Best with tighter Eps |
| --- | --- | --- | --- |
| one-span S, smooth paths | 80 | 1.4e-5 | 1.2e-6 |
| one-span S, rounded halves | 16 | 1.4e-5 | 1.2e-6 |
| arc, rounded halves, first run | 16 | 5.1e-6 | 4.6e-6 |
| arc, rounded halves, frozen run | 8 | 5.1e-6 | 4.6e-6 |
| sliver span at an end, normals reversed | 8 | normal 2.0 | not an area miss |

Eps from 1e-13 to 1e-16 brings none of the 120 area misses inside 1e-7. All
remain misses. The four-span S profile of the frozen fixture is a different
input, not convergence of these files. `originals/` keeps the fixture and
referee source of those two runs, which had been edited in place; each matches
the hash its run recorded.

## 5. Warnings

The frozen gate prints divide, overflow and invalid warnings from `matmul`.
`matmul.py` gets the same three from an array of ones times the identity, whose
product is exact. They are status flags raised inside this host's BLAS. The
supplement writes its products out with `einsum` and raises on every such fault.
When it runs the frozen gate it keeps each warning, allows only that kind, and
checks the frozen placement against the written-out sums.

## Limits

Dense samples are not whole-surface proofs. OCCT reads STEP only; XT is checked
by the native reader.
