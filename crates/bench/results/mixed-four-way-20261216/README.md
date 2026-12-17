# Mixed spherical fillet networks

Offline original synthetic development geometry. No Onshape calls, imported
vendor geometry, per-case dispatch, benchmark tuning or new parity claim.
Exact remains the default.

Constant-radius balls rolling between two spherical walls have a circular
centre locus: the intersection of the two offset spheres. The rolling face
now retains the resulting exact torus when it agrees with the fitted strip.
Its trims keep their existing tolerance checks. This avoids projecting later
rolls onto an unnecessarily bounded, piecewise fitted surface. Acceptance
includes sampled carrier distance and normal checks; it is not a formal
whole-surface error certificate. Variable-radius and unsupported carriers
retain the existing fitted-surface path.

Mixed corners stage the smaller convexity group first. A balanced corner can
try the opposite group once, with unchanged radius, contact, fold and topology
checks. Rail inheritance allows an extended interval on the identical carrier
only when its overlap is resolvable in model space. Endpoint-only contact and
disjoint intervals are not inherited. Monotone parallel section selection now
precedes endpoint projection so a section construction uses one consistent
station map.

The fixed development family has 27 cases: three Boolean expressions of four,
five or six unequal spheres, each at three scale/pose combinations. The final
receipt retains all cases and the 20-second per-case deadline. All passing
cases have **four active walls**; some five-/six-input Boolean expressions
eliminate walls. Input count is not vertex valence. The original three
four-wall constructions previously rejected mixed vertices above valence three;
`baseline-three.json` records that narrower baseline, not a 27-case baseline.

Regression tests check 15 successful networks, all output edge contacts and
normals, one solid region and closed tessellation. Two unresolved higher-valence
cases check transactional rejection, not support. Unit tests independently
check spherical offsets and exact torus contacts at 24 scale/pose/orientation
combinations, plus 60 directed/periodic overlap controls. Existing curved-network
contact coverage includes both fitted and analytic rolling supports.

The native probe additionally checks XT structural roundtrip and STEP readback.
Independent OCCT results validate the native STEP files and compare their
volumes. These are exchange readbacks, not equivalence to an independently
constructed fillet. Separate OCCT construction diagnostics are preserved:
it successfully fillets the five-way and asymmetric four-way examples that
remain unresolved here. It rejects the six-way example; that does not prove
geometric impossibility. Two original four-way OCCT fillet constructions have
roughly 1.3e-7 relative volume differences from the native staged construction;
these must not be confused with the much smaller STEP readback differences.

Outstanding failures are explicit: true five-/six-way fans require consumed
stopping-face topology; the asymmetric four-way examples need a consistent
seam-crossing construction. An endpoint-seed experiment did not help. A forced
parallel-section fallback repaired endpoint gaps but created incorrectly
oriented loops and was discarded. Neither the topology check nor the G1 guard
was relaxed. Arbitrary mixed higher-valence and non-spherical networks remain
open work.

Elapsed times are diagnostic wall times, not a controlled performance study.
Generated geometry and executable copies stay in the ignored referee cache.

Final result: **15/27 native cases pass**, **12/27 remain explicit failures**,
no exclusions or timeouts. All15 accepted exports are valid single solids in
OCCT; maximum relative readback volume difference
**5.548e-10**. Maximum sampled edge/support
gap is **6.690e-10** (body tolerance1e-8); maximum sampled normal-vector
difference is **5.888e-7** (limit2e-5). All **1074** release all-feature workspace
tests, formatting and both strict Clippy modes pass on the combined published
sheet/import base. Source commit **cb24f0e**.

`source.patch` applies to the base in `validation.json`, including new tests.
The probe manifest and scripts retain this Mac's local paths; adjust those
paths to reproduce in another checkout. Request/response caching is not involved:
all these checks are local native/OCCT executions.

A final integration replay also retains **72/72** imported Boolean successes
on the unchanged frozen12-file plan (same15-second deadline). Input/result
fields are unchanged except timing and last-bit volume rounding on one input.
This replay uses the combined published projection changes and the fillet fix;
it does not rerun or relabel the previously recorded independent references.
