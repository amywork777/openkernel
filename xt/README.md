# XT text interoperability notes

Target the public 12006 part format. Section and page numbers below refer to
the printed pagination of the [April 2008 reference](../SOURCES.md).

* Physical layout (pp. 13–17). Remove record padding and CR/LF before parsing.
  A wrap can even split a number. A numeric delimiter belongs at the start of
  the next line if a wrap would leave it trailing. Read counted strings by
  byte length. Flags, signs and the unset marker can touch the next field.
* Logical layout (pp. 4–12). Build an index before resolving links. The single
  part starts at index 1, independent of record order. Index zero is null.
  Distinguish these references from the unique node IDs of entities in a part.
  The terminal pair is 1 0. Unknown layouts require a schema, so fail explicitly.
* Topology (pp. 21–27, 87–99). An outward-oriented solid face belongs to two
  shells. Its front borders void and its back borders material. The body region
  chain begins with the exterior void. A complete sphere needs one face and
  no trimming loops, artificial seams or pole vertices. A loop walks directed
  fins with the face to the left. Each solid edge has two opposite fins. A fin
  references its destination vertex. A closed ring edge can omit both endpoints.
* Precision (pp. 24, 87). Typical size and linear resolution are 1000 and 1e-8.
  An unset vertex or edge tolerance implies half the linear resolution. A
  tolerant edge uses per-fin surface curves. Never coerce it to an accurate edge.
* Schema choice (pp. 11–12, 87–90, 100–102, 116–117). Follow the worked
  12006 stream for the body and pointer block lengths. Its body ends with the
  vertex link and its block has count, next and entries. Later indexed-transmit
  fields described in the node catalogue are absent in that example. This
  interpretation needs independent interoperability testing.

## Text profile

The record codec reads and writes solid, sheet and wire bodies, individually or as a part array with schema 12006,
optional user fields and attribute lists. It handles points,
lines, circles, planes, cylinders, spheres, accurate edges and vertices,
ordinary closed fin loops and vertex-free circular edges. Both senses of an
oriented face are preserved independently. The combined normal agrees with
the natural surface normal when the face and surface signs match (p. 80).

The reader resolves forward and sparse references before checking chains.
As specified on p. 11, absent indices become null. A null required reference
is an error. Results preserve entity IDs, geometry, resolution and orientation.
Rewriting can change the physical header, wrapping, numeric spelling and node
order. The human-readable header is metadata. The trailer is
recognized only at a field boundary, even when an escaped delimiter spans
physical lines. The counted internal schema selects the record layout.

The following are outside this profile and may return an error.

- Other schemas, embedded schema deltas, binary, partitions,
  and indexed transmit.
- General dependent surfaces and attributes on private UV curves in ordinary body imports.
  Use the record-level API below.
- Some implicit extensions and non-collective assemblies.
  Collective assemblies use separate entry points.

Run `cargo test -p openkernel-xt` from the workspace. The original
[corpus](tests/corpus/README.md) checks the wire model independently of
the writer. No test uses a vendor runtime. A successful self-round-trip
does not establish acceptance by another CAD application.

## Additional analytic records

The codec also supports ellipses (32), cones (52) and tori (54).
The cone is R(u, v) = P + vA + (X cos u + Y sin u)(r + v tan a), the
form Onshape's exports follow, and not the `P − vA` printed on pp. 57–58
(see "Onshape version 12 exchange" below). For positive local radius ρ it gives
du × dv = ρ (radial − axis tan(a)) with Y = axis × X, so the natural
normal points away from the axis and a frustum's face and surface have
the same sense. The test checks the actual normals against the slope of
a known frustum rather than the derivative code.

## Spline exchange

The reader and writer support 3D polynomial and rational B-curves and
tensor-product B-surfaces (printed pp. 35–43 and 67–70). Control vertices
are encoded in Cartesian triples or homogeneous quadruples. Knot values and
multiplicities are separate variable-length records. The adapter checks
array sizes, domains, weights, closure and periodic flags against the core.
Construction curves, surfaces and points are kept on their own body chains.

The implementation uses V-fastest control nets and expanded periodic
representations with repeated poles as described on p. 37. A rational
9 × 2 net returned in that order from Onshape. Interoperability for
compact periodic layouts remains unverified. The reader accepts optional self-intersection
classifications and unextended B-surface domains (records 135 and 125,
pp. 43 and 70–72). It checks the domain and closure flags against the net.
The null extended intervals use four unset scalar fields. Classification
results are advisory and are discarded on write. The writer classifies each knot vector
independently using its distinct spacings and multiplicities. Geometric
form remains unknown. Two-dimensional NURBS parameter curves are
kept as part of SP-curves.

## Attributes and groups

`read_text` and `write_text` exchange body annotations through the core
store. This includes user definitions (9000), colour (8001), name (8017),
body-owned groups, ordered memberships, field names and action codes
(pp. 24–25, 103–115 and 126). A document shares each definition across
all parts. Conflicting definitions with the same name fail. An unused
definition is omitted. Group member dummy labels are regenerated as zero.

Character values and definition names must be printable ASCII. Use
Unicode fields for arbitrary UTF-16 code units. Unicode field labels
must decode as strings. Empty arrays and absent field links both map
to empty values. Pointer fields are always empty. User-defined tag
fields are unsupported. Only one colour per owner is
accepted. Body edits use the core's attribute actions.

Attributes on directed fins attach to their core handles. A loop with
one isolated vertex uses an auxiliary fin in XT with no edge and a null
sense (?). Older positive placeholders also read. For attributes on that
auxiliary fin, use `read_with_vertex_loop_attributes` and pass the
returned attributes with their body to `write_with_vertex_loop_attributes`.
Each entry retains its loop ID, attribute ID, definition handle and
values. Ordinary `read_text` reports unsupported metadata on these
auxiliary fins. Record rewriting retains numbered attribute lists,
while body export regenerates the list with ID zero.

The material records on pp. 123–127 cover body and region density, mass
per unit area or length, vertex mass and face transparency. These are
stored as annotations with their original values and any unit strings.
The codec does not compute a weighted mass or render transparency.

For callers maintaining a separate face or edge colour table,
`read_coloured` and `write_coloured` exchange unannotated bodies plus
the table. This separate path rejects other metadata. Table entries
use body-local node IDs and must be maintained by the caller after edits.

## Record-level rewriting

`rewrite_text` decodes and re-encodes file records without constructing
a kernel body. It retains auxiliary spline fields, colour metadata and
trimmed analytic, regular intersection or NURBS curves, including geometric-owner rings.
It checks trim sense, domain, sampled endpoints and vertex tolerances.

### Explicit trims and tolerant fins

The body codec maps explicit intervals to `Curve::Trimmed`. The basis
carries the direction, the trim's own sense is positive and the first
parameter is in the base domain. A trim can cross a periodic seam.

An accurate edge incident to a tolerant vertex needs a trim even if
its core curve is untrimmed. The writer adds a wrapper with a higher ID
than the basis. The reader treats a newer, unannotated, unshared wrapper
at such a vertex as implicit only when projecting the vertices recovers
the exact interval. Conversely a private unannotated basis with a higher
ID than its sole trim folds into that trim. These are OpenKernel
conventions. The format does not distinguish generated wrappers.
Use `rewrite_text` to retain original helper IDs and basis sharing.

A tolerant edge carries no space curve. Every non-dummy fin owns
a trimmed `Curve::Sp` on the adjacent surface. The writer emits a private
2D control net of UV pairs or weighted UV triples. The reader selects
the traversal matching the fin's vertices, keeping the written direction
when both fit. Curve and group IDs on the trim survive, while the helper
SP and UV records may be renumbered. An SP basis with its own group or
attribute keeps a separate handle. The writer links it back to a trim
when the basis value identifies it uniquely. The unused distance on an
SP record survives record rewriting and has no effect on edge precision.
Curve values in the core include
their supports. A fin's face disambiguates equal surfaces on export.

At record level the codec also retains offset, swept and spun surfaces
(60, 67, 68). See pp. 65–67 and 73–76. It checks reference rings, basic
profiles, unit directions, paired axis degeneracies and offset sense,
distance and exclusive basis ownership. Body import converts regular
analytic offsets of planes, cylinders, cones, spheres and ring tori
to their exact parallel surfaces. A sweep or revolution that reduces
to one of these analytic surfaces may itself be the basis of a single
offset without UV dependants. Its converted sense determines the signed
displacement, including when the profile and spin axes swap. Cone offsets move both the reference
circle and its centre because the natural normal points inward and down
the axis. Explicitly invalid offsets and collapsed radii are rejected.
Body export preserves the resulting surface and the original basis as
separate entities. Use record rewriting to preserve the dependency.

`rewrite_text` also preserves body-owned groups with homogeneous or
mixed members. Membership is checked in both directions, including a
face or edge that also carries colour (pp. 113–115). Assembly groups remain unsupported.

User-defined attribute records (9000) and name records (8017) survive
record rewriting. The codec checks per-definition and per-owner chains,
including attributes on the body, shells and groups. It retains action
codes, field labels and arrays of integer, real, text, point, vector,
direction, axis and Unicode values. See pp. 102–115. Rewriting does not
run attribute actions. A run of spaces too long to encode in a physical
record yields an error. Attribute labels are data, never commands.

## Collective assemblies

Use `read_assembly` and `write_assembly` for a single flat root with
positive instances of bodies (pp. 78–79, 83–87). Each instance references
a zero-based slot in `parts`. Loading orders definitions by first use and
checks both the assembly sequence and each part's occurrence chain.
Transform and instance IDs belong to the assembly. Body IDs remain local
to each definition. The reader multiplies XT translation by scale when
constructing a core transform and checks the flags against its components.

Use `read_graph` and `write_graph` to retain nested assemblies. The root
is `assemblies[0]`. Instances reference either a subassembly or a body
by zero-based index and store a local placement. Loading discovers
definitions breadth first. Both paths check for cycles and disconnected
definitions without expanding occurrences. Flat readers reject nested
input. Affine shear, perspective, construction geometry within an
assembly and attributed assemblies are unsupported.

## Intersections

Charts (38/40/41, pp. 44–48) retain ordered positions, both support links,
end limits and error estimates in record rewrites. The body codec accepts
regular open or closed branches with explicit base parameter and scale. It resolves
each support to a unique matching surface definition during export.
One negative surface sense swaps operand order between XT and the core,
preserving the natural tangent direction. Export leaves error estimates
unset. An end where the supports touch and cross is written as a limit of
type `T` beside a chart that stops short of it, and is read back the same way;
other singular limits require rewriting.
Independent checks of the interior parameterisation remain outstanding.

Spline validation also runs for record rewriting. Interior multiplicities
are limited to the degree. A periodic curve needs matching tangent
directions at the seam, and closed nonperiodic splines cannot be directly
attached to topology (pp. 36–39). The reader probes surface normals
across periodic seams and, on faces, across full-multiplicity interior
knots at three sites in each transverse span. These tests can reveal a
crease but cannot certify global G1 continuity or exclude self-intersections.

`rewrite_text` preserves optional helix descriptions for curves and
surfaces (records 163 and 184, pp. 43–44 and 72–73). It checks ownership,
handedness, unit axis, increasing turn limits, positive pitch, nonnegative
tolerance, the surface form flag and the reserved gap field. It does not
verify the geometric fit to the helix. Ordinary body import uses the
spline geometry and drops this advisory metadata. Use
`read_with_helices` to inspect the axis, handedness, turns, pitch,
reference point and stated fit tolerance in owner ID order. Use
`write_with_helices` to keep the classifications for unchanged splines.
It rejects missing, duplicate or modified owners. Use `rewrite_text`
for private UV curves.

Original and extended B-surface ranges and flags are retained by
`rewrite_text`. A control net spanning the entire extended domain can
be imported into a body. Exporting that body preserves the full net
but drops the pre-extension bounds. When a polynomial or rational net spans only the
original domain, the reader first clamps any open end that needs to
move. Inserting the boundary knot and discarding the exterior pole
leaves the valid surface unchanged. Reversing knot insertion in
Cartesian or homogeneous coordinates then continues the end span to the requested
limit with unchanged UV coordinates. This requires a nonempty end
span, finite poles, positive weights and unchanged closure. If extrapolation
produces nonpositive weights, the reader tries knot insertion on affected
spans before division. This exact subdivision is bounded to 24 attempts
and four times the original pole count. A positive denominator alone
does not guarantee conversion within these limits. Extension
along a periodic direction remains unsupported. Record-level rewriting
preserves implicit extensions even when body conversion fails.

## General bodies

Type 6 permits mixed dimensions, disconnected components and
non-manifold topology (pp. 26, 88, 92 and 96–97). The writer rotates
each edge's radial order to begin with a positive use followed by a
negative one. A missing sense gets a dummy record. Import checks the
entire ring, recovers endpoints from the first pair and restores the
cyclic order of all visible uses. Face and edge geometry are required.
For tolerant edges the record checker compares all visible fins pairwise,
including multiple uses of the same sense. Dummy fins carry no curves.

Fin checks split the sampling grid at the UV curve's knots. On spline
supports they also locate crossings of surface knot lines bracketed by
UV samples. A narrow support span can contain a large excursion even
along a straight UV segment. Undetected turns between samples are still
possible. The test measures the distance between sampled traces in
model space and does not certify a continuous error bound.

## Rolling-ball blend records

`rewrite_text` preserves regular rolling-ball surfaces (56) and
construction boundaries (59), including signed offsets, spine sense
and paired limits on periodic spines. Each boundary identifies the
support opposite its stored index. Checks cover the dependency rings,
unit weights, reserved fields, equal absolute radii and boundary slots.
For line, circle and ellipse spines the reader samples signed offsets
on planar, spherical and cylindrical supports. It checks the direction
of a straight spine against a plane and tests analytic limit positions.
Other supported shapes receive structural checks only. Sampling cannot
prove a continuous fit. The codec does not infer the undocumented shape
of a boundary surface. Cliff-edge blends remain unsupported.

Body import recognizes two exact cases on a single face without spine
limits or dependent UV geometry.

- A circular spine becomes a ring torus when both complete contact
  circles bound the face and the supports have rotational symmetry
  about the spine axis. Supported bases are perpendicular planes,
  coaxial cylinders, positive cone sheets, spheres centred on the axis
  and coaxial ring tori. The signed contact displacements in a meridian
  determine the orientation of the intervening arc.
- A straight spine between two planes becomes a cylinder when the
  loop alternates between two contact lines and two minor circular arcs.

A contact may also be an intersection between a support and the
corresponding construction boundary (59). The reader recovers the
line or full circle directly from the spine and signed offset. Chart
points must follow the contact in order. Closed charts must traverse
exactly one turn. The chart sets the natural direction before the
curve sense is applied. Only an unattributed boundary with one
independent intersection is consumed this way. Its construction ID
and the original chart parameters are lost on analytic conversion.

Support order and spine sense determine surface orientation. Body
export writes the analytic patch and keeps the spine as construction geometry.
Use record rewriting to keep the rolling-ball definition or its explicit
boundary records.

## Sweeps and revolutions

For body import, a straight section swept along a nonparallel vector
becomes a plane. A circle swept along either normal becomes a cylinder.
Revolving a line parallel to its axis gives a cylinder. A line crossing
the axis obliquely at a stated parameter limit gives a cone on the
specified side of the apex. Spinning a circle in an axial plane produces
a ring torus when the profile clears the axis. For an on-axis centre,
explicit limits must select the half-circle between the poles on the
positive side of the given radial axis. This gives a sphere.
A complete ellipse in the axial plane that stays clear of the axis
becomes a doubly periodic rational surface. Revolving a spline without axial limits
uses the core's rational surface of revolution. These conversions retain
surface orientation and can change UV coordinates. The reader transforms the UV
control points of surface curves on line and normal circle sweeps,
cylindrical and conical line revolutions, and circular meridians spun
into spheres and ring tori. These transformations include shear, axis
exchange, sign reversal, translation to the cone apex and shifts of
the meridian angle. The rational weights stay unchanged. Intersection
charts can use converted swept or spun supports because their samples
are in model space. Other UV-dependent conversions are rejected.
Record rewrites preserve
the generating curves, optional reference direction and limits.

## Application fields

`read_with_user_fields` returns bodies plus opaque signed 32-bit words
keyed by the original global file indices. The payload header determines
the width (0 to 16). Only records marked visible in the table on printed
pp. 116–118 carry these words, including some records without entity IDs.
For collective assemblies, `read_graph_with_user_fields` returns the
shared graph and the same index map, including instances and transforms.
`rewrite_text` preserves the words and file indices on bodies, part
arrays and assemblies. Ordinary body and graph readers reject nonzero
widths to prevent silent metadata loss. Body and graph writers allocate
fresh indices and write zero-width fields.

## Surface curves on accurate edges

An accurate edge can reference an SP-curve directly. The body codec
retains its rational or polynomial 2D net, surface reference and sense.
A vertex-free edge needs a smooth closed curve in space. Its UV endpoints
can differ by a surface period. Direct curves and standalone construction
curves are sampled over their full domains. A trim used on a tolerant
fin is checked over just the interval used by that fin. Support and
curve records follow the ownership rules on printed pp. 52–53 and 91.

## Part arrays

The reader follows the root pointer list in link order even if the
records occur out of order. The first block can have variable capacity
and may be empty when followed by a continuation. Subsequent blocks
have 20 slots and must use at least one. Rewrites consolidate the
root list into one block. Application words remain keyed by the
original visible record indices. See printed pp. 101–102.

For a single swept wall between two vertex-free parallel rims, an
oblique circle, ellipse or planar periodic B-curve can become a ruled
B-surface. The reader projects the rims on the profile normal to bound
the sweep parameter, translates the poles to each end and repeats each
weight along its ruling. This retains the signed sweep parameter.
Analytic profile angles become rational parameters. The adapter rejects
dependent UV geometry, coplanar sweep directions and nonplanar profiles.
The unbounded extension outside the wall is omitted from the body.

## Onshape version 12 exchange

See [the referee log](../REFEREE.md) for external tests. Write full
80-column character-set lines and header trailer. For definition 80,
the worked 12006 example goes directly from eight actions to owner
flags. The writer does the same for unnamed fields. The reader also
accepts the catalogue's field-name pointer. Named fields still use that
layout and have not been verified externally. Both documented nominal
geometry states are accepted. The writer retains state 1. Definitions
8038 and 8040 are preserved as ordinary Unicode and real fields with
their declared owner flags. No special modelling behaviour is inferred.

The Onshape version 12 frustum uses a cone axis towards the widening
end, with positive surface and face senses on an outward mantle. The
public formula on p. 57 has the opposite axis. The core follows the
exports, so record 52 maps field for field in both directions and a
surface curve on a cone keeps its u. The frustum, two chamfered
cylinder rims and a tilted pointed cone passed live tests. Cone files
from before 46b9470 followed the printed formula and need regeneration.

A 9 × 2 rational spline wall on a cylinder was accepted by Onshape
and exported in the same V-fastest order. The returned record 125
repeated the original domain in its extension fields. This is treated
as an unextended surface only when both ranges equal the knot domain
and the extended boundary codes match the originals exactly. Other
extensions retain their normal validation.
