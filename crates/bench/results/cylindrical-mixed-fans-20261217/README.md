# Cylindrical stopping fans

This milestone fixes local support-intersection windows that were incorrectly
centred on the origin of unbounded surface charts. Windows now follow the
actual endpoint coordinates and local surface derivatives. Exact intersection
trims and positive cylindrical stops retain the existing contact, incidence,
locality, feasibility, and tangent checks. No acceptance threshold was changed.

All nine original four-, five-, and six-way mixed cases pass at three scales
and poses. The frozen pre-change executable accepts none of these nine.
Source topology is preserved, each original support remains, the result has
one solid region and a closed tessellation, and all sampled edge contacts and
normals pass the unchanged checks. Oversized inputs reject transactionally.
A separate test moves cylinder chart origins without moving their geometry.

Native STEP/XT checks and OCCT STEP readback pass for all nine new cases.
The unchanged 27 network controls and six primary controls also pass native
and OCCT checks. Every OCCT result is a valid single solid, with relative
volume difference below 1e-8. All 72 imported Boolean controls exactly match
a freshly rebuilt f17101d baseline after excluding only timing and log fields.
Formatting, both strict Clippy modes, and full release/all-feature workspace
tests pass. Exact counts, hashes, and measurements are in validation.json.

This is not arbitrary-support fan support. The primary mixed strip still has
two spherical walls and an exact torus carrier. Local centre continuation
supports positive spheres/cylinders and one inward regular ring torus.
Finite checks do not certify all branches, and readback does not establish
agreement with an independently constructed reference fillet.
