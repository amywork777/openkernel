# Clean-room source register

## Astra · XT text and interoperability

- Siemens, [Parasolid XT Format Reference, April 2008](https://ww3.cad.de/foren/ubb/uploads/Rainer%2BSchulze/XT_Format_April_2008_tcm73-62642.pdf), publicly published reference accessed via CAD.de on 2026-12-14. SHA-256 `6a1c3b48aac8577dac96fda4a24b2aca460ff8897fa04915487a93af9ed7792a`. Used for wire encoding, schema and model semantics. No vendor files included in the repository.
- Amy's task and compatibility instructions, 2026-12-14. Local workflow guidance only (no CAD data or implementation) from pstack skills `principle-boundary-discipline`, `principle-test-behavior-not-implementation`, `tdd` and Codex PDF reading skill.
- Additional local pstack workflow guidance from `principle-sequence-verifiable-units`. XT fixtures are original constructions from the public reference, not exported by proprietary software.
- Fable's local `ARCHITECTURE.md` and OpenKernel workspace types provide the integration contract for XT.

## Fable · architecture, geometry and topology

- Siemens, Parasolid XT Format Reference, April 2008. Same public document and SHA-256 as Astra's entry above, downloaded from the same URL on 2026-12-14 to a temporary directory outside the repository. Used for the logical entity model (pp. 20–27), the curve and surface parametrisations (pp. 31–61), the sense rules (p. 80), the body, shell, face, loop, fin, edge and vertex fields (pp. 87–99), and the resolution and size-box values.
- L. Piegl and W. Tiller, *The NURBS Book*, 2nd ed., Springer, 1997. Concepts only, recalled from the published text: the Cox–de Boor recurrence, knot span search, basis function derivatives, rational curve and surface derivatives by the quotient rule, knot insertion, and the rational quadratic form of a circular arc. No code copied.
- M. Mäntylä, *An Introduction to Solid Modeling*, Computer Science Press, 1988, and B. Baumgart, "A polyhedron representation for computer vision", AFIPS 1975. Concepts only: half-edge style boundary models, Euler operators and the Euler–Poincaré formula.
- K. Weiler, "The radial edge structure: a topological representation for non-manifold geometric boundary modeling", 1988. Concept only: ordered uses of an edge by faces, which matches the fin ring in the XT reference.
- Apache License 2.0, the standard unmodified text (as published at https://www.apache.org/licenses/LICENSE-2.0.txt), copied from a `LICENSE-APACHE` file in the local Cargo registry cache, for `LICENSE`.
- Local pstack workflow guidance (`architect`, `principle-model-the-domain`, `principle-type-system-discipline`, `principle-sequence-verifiable-units`, `principle-prove-it-works`). No CAD content.
- Not consulted so far: OpenCASCADE, truck, Fornjot or any other kernel's source code.
- Second-source check of the cone formula, B-spline storage and parameter ranges, 2026-12-14, by a research sub-agent under the same clean-room rules. Four more public documents were read, all into a temporary directory outside the repository: Siemens, *JT File Format Reference* v10.6 Rev D (10 Feb 2026, XT annex, p. 285), from the zip linked on the Siemens JT Open Program page (`static.sw.cdn.siemens.com/.../siemens-jt-v-10-6-file-format-reference-rev-d-10-feb-2026.zip`); *JT File Format Reference* v10.0 Rev-B (2014, Annex E §E.5.2.2.3, pp. 443–465), `plm.automation.siemens.com/en_us/Images/JT-v10-file-format-reference-rev-B_tcm1023-233786.pdf`; *JT File Format Reference* v9.5 Rev-A (2010, Appendix F, which embeds the XT Format Reference of November 2008, p. 391), cad.de forum mirror; and UGS, *Parasolid XT Format Reference*, October 2006 (p. 55), third-party mirror at `13thmonkey.org/documentation/CAD/Parasolid-XT-format-reference.pdf`. All four print the same cone formula and axis remark as the April 2008 edition. They are reprints of one text, not independent derivations. One site that appeared to host the licensed documentation suite was recognised from its listing and not opened, and a search-engine summary attributed to it was discarded and not used.
- Astra, expanded roadmap. Local pstack benchmark-checklist for measurement methodology. Additional XT research in the same public April 2008 reference.
- Public benchmark discovery only, no implementation input. Siemens [public release article](https://blogs.sw.siemens.com/plm-components/parasolid-v39-0-advancing-the-future-of-geometry-modeling/) and [public product sheet](https://www.plm.automation.siemens.com/media/global/en/siemens_parasolid_with_convergent_modeling_fact_sheet_tcm27-70396.pdf) search excerpts did not supply a matched XT workload.

## Astra · STEP exchange

- [Truck](https://github.com/ricosjp/truck), Apache-2.0, public truck-stepio output module. Consulted for STEP Part 21 exchange conventions only, original Rust implementation. [Framing](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/mod.rs) blob 826e5ee1d4b27ef991a3e66431f6b69a1161078c, [B-rep relationships](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/topology.rs) 8d4d6a5e91a363df3ee373e03d0f89ca43a68924, [geometry](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/geometry.rs) c122f77010e5c9423f2b24ace3a8aec4e9891796 and [product and unit contexts](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/assy.rs) eef13d605b5a6508b5fdca63187ae9f20b98163f.
- Public comparison search, [Open CASCADE 6.6.0 release notes](https://dev.opencascade.org/sites/default/files/pdf/Release_Notes_6.6.0.pdf), pp. 7–8. Public search excerpts only, no comparable single-shell workload or timing. No figures inferred.
- Astra, STEP curve association records. [Truck STEP input module](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/in/mod.rs), Apache-2.0, blob 88f35b05bbc30c500ef5a262d5163e2b1fe7b051. Used for the public record structure and representation choices of surface and seam curves. The intersection curve example is in the output geometry source above.
- Astra, STEP sweep descriptions and profile references. Used the previously logged Truck input and output geometry modules for polyline, extrusion, revolution and axis placement conventions. OpenKernel supplies the rational surface-of-revolution construction.
- Astra, mesh acceptance tests. Jacobson, Kavan and Sorkine-Hornung (2013), [Robust Inside-Outside Segmentation using Generalized Winding Numbers](https://igl.ethz.ch/projects/winding-number/robust-inside-outside-segmentation-using-generalized-winding-numbers-siggraph-2013-compressed-jacobson-et-al.pdf#page=4), §4.1. Used the signed solid angle of each triangle to test material occupancy away from the boundary, independent of the core ray classifier.
- Astra, flat STEP assembly exchange. Used the previously logged Truck output assembly module for the public STEP product, shape, occurrence and placement record relationships.

## Astra · XT tolerance and assembly extensions

- The same public April 2008 XT format reference logged above, printed pp. 20–21, 78–81, 83–87 and 99. Used for nested collective assembly links, local IDs, placement and trim semantics. The thin-block, crossed-cylinder and assembly graph fixtures use original constructions.

- Astra, body annotations. The previously logged public XT reference, printed pp. 24–25 and 103–115, for shared definitions, owner and type chains, group memberships and typed fields. Local integration contract in OpenKernel 71f7b32.

- Astra, April 2008 XT reference as above, printed pp. 36–41, 52 and 123–127 for knot classification, parameter curves and material attribute layouts. Nested STEP product exchange uses the same public Truck assembly references as flat assemblies. The rounded block and offset bore calculations use original elementary solid and section integrals.

## Fable · intersections, booleans, attributes (milestone 3)

- The same public April 2008 XT format reference logged above. Printed p. 48 for the chart of an intersection curve and how its parameter runs between chart points. Printed pp. 103–115 for attribute definitions (field types, owner classes, the action at each event and the table of the seven standard classes), attributes, field value nodes, groups and members of groups. The choices the reference leaves open (what groups do at a split or a merge, how a general transformation divides into events) are OpenKernel's own and are documented where they are made.
- Surface intersection by marching. C. Bajaj, C. Hoffmann, R. Lynch and J. Hopcroft, "Tracing surface intersections", Computer Aided Geometric Design 5, 1988, and R. Barnhill and S. Kersey, "A marching method for parametric surface/surface intersection", Computer Aided Geometric Design 7, 1990. Concept only, from general knowledge of the literature, no text opened: step along the cross product of the normals, pull the point back onto both surfaces, shorten the step where the curve turns.
- Small loops. T. Sederberg and R. Meyers, "Loop detection in surface patch intersections", Computer Aided Geometric Design 5, 1988. Concept only, from general knowledge, no text opened: a closed loop surrounds a point where the normals of the two surfaces line up. The test used here (the slope of the signed distance keeps its direction over a cell, and a signed distance changes no faster than position) is OpenKernel's own.
- Boolean operations. A. Requicha and H. Voelcker, "Boolean operations in solid modeling: boundary evaluation and merging algorithms", Proceedings of the IEEE 73, 1985, and C. Hoffmann, *Geometric and Solid Modeling*, Morgan Kaufmann, 1989. Concepts only, from general knowledge, no text opened: intersect the boundaries, split faces along the intersection, classify each part as inside, outside or on the other solid, keep the parts the operation selects. Classification by counting ray crossings is the standard point-in-solid test.
- Root finding. The Illinois variant of false position (M. Dowell and P. Jarratt, BIT 11, 1971) and golden-section search (J. Kiefer, 1953), both from general knowledge.
- Not consulted for any of this: OpenCASCADE, truck, Fornjot or any other kernel's source code, and no Parasolid material other than the public XT format reference.

- Astra, public April 2008 XT reference already logged above, printed pp. 62–67, 80–81 and 117. Used the rolling-ball spine, signed offset convention, construction boundaries, owner rings and record numbers. The STEP planar parameter-curve lift uses the Truck input and output geometry sources logged above for the record layout. The affine lift and test data are original.

- Astra, same public April 2008 XT reference, printed pp. 4, 11–12 and 116–118. Application word count, location after visible records and visibility by type. Printed pp. 36–38 for positive rational weights and the control hull used in planar fin checks.

- Astra, cylindrical STEP parameter lines. Reused the public Apache-2.0 Truck input module logged above for the cylinder placement and parameter curve association. Derived the circle and axial line in the OpenKernel frame. The rotated millimetre quarter-cylinder file is original.

## Fable · tolerant edges, trimmed and SP-curves, evaluation (milestone 3, second part)

- The same public April 2008 XT format reference logged above. Printed pp. 23–24 for which of an edge and its fins carry curves and what the tolerance of an edge means, pp. 48–49 for trimmed curves (basis curve, two parameters and their points), p. 52 for SP-curves (a 2D B-curve in the parameter space of a surface). The reference does not say which way a fin's curve runs, and the kernel's choice (the way the fin runs) is its own.
- Curve interpolation. L. Piegl and W. Tiller, *The NURBS Book*, 2nd edition, Springer 1997, section 9.2.1 (global interpolation with chord-length parameters and averaged knots) and section 2.3 and algorithm A3.2 for de Boor evaluation and derivatives by differencing control points. Concepts from general knowledge, no code copied. The banded elimination and the evaluation without allocation are my own.
- Nearest-point searches. Bounding boxes over groups of samples, with a group skipped when its box is further than the nearest sample found: the ordinary branch-and-bound idea behind bounding-volume hierarchies, from general knowledge. Merging close points by sorting them into cells as wide as the merge distance is the ordinary uniform-grid method, likewise.
- Skipping a dip in the distance from a curve to a surface when the curve cannot reach the surface from there rests on the distance to a set changing by no more than the distance moved (it is 1-Lipschitz), a standard fact.
- Not consulted for any of this: OpenCASCADE, truck, Fornjot or any other kernel's source code, and no Parasolid material other than the public XT format reference.

## Fable · sweeps, blends, merged faces and facet tolerances (milestone 4, first part)

- Sweeps. Extruding and revolving a flat profile of lines and arcs into planes, cylinders, cones, spheres and tori is elementary solid geometry, from general knowledge. The tests use Pappus's centroid theorems for the volume and area of a solid of revolution, and the area and centroid of a circular segment and sector, all standard results.
- Rolling-ball blends. The idea that a constant-radius blend is the envelope of a ball rolled in contact with two faces, with a cylinder along a straight edge, a torus round a circular one and a sphere where three meet, is the standard description of such blends in the solid modelling literature (J. Rossignac and A. Requicha, "Constant-radius blending in solid modelling", *Computers in Mechanical Engineering*, 1984, is the usual reference). The concept is from general knowledge and the paper was not opened. Making each blend as a tool solid and applying it with the kernel's own booleans, the corner tool with its three planes through the ball's centre, and the run-on at slanted ends are my own design. Astra's reading of the public XT reference (pp. 62–66, blend and offset surface records) is noted in COORDINATION.md and is not used by this code, which only makes cylinders, tori and spheres.
- Test values for blends. The area between a square corner and a quarter circle, the volume common to two such prisms at a corner (an integral of the square of the section's width), and the Steiner formula for a box grown by a ball (volume `V + S r + π r² L/4 + 4π r³/3` for edge length sum `L`) are worked by hand from elementary calculus.
- Equal cylinders with crossing axes. That the points equidistant from two lines through a common point lie in the two planes through it that bisect the lines, and that a plane cuts a cylinder in an ellipse, are elementary geometry, from general knowledge.
- Loops on a torus. Sorting loops into faces by crossing counts taken modulo the counts of the closed paths round the surface is the intersection-number argument from the elementary topology of the torus, from general knowledge.
- Facet tolerances. The second-order estimate that the middle of a chord is off the surface by an eighth of the second fundamental form applied to the chord, and that the form applied to the chord is the chord dotted with the change in the normal, is standard differential geometry (M. do Carmo, *Differential Geometry of Curves and Surfaces*, Prentice-Hall 1976, chapter 3), from general knowledge. Triangulating in a plane scaled by the allowed step is the ordinary idea of a Delaunay triangulation under a diagonal metric.
- Not consulted for any of this: OpenCASCADE, truck, Fornjot or any other kernel's source code, and no Parasolid material other than the public XT format reference.

## Fable · offset and hollow (milestone 4, second part)

- Offsets of the analytic surfaces. That the surface a fixed distance from a plane, cylinder, sphere, cone or torus is another of the same kind (a cone keeps its half angle and its radius changes by the distance over the cosine of that angle) is elementary geometry, worked by hand from the parametric formulas in the public XT reference already logged.
- Keeping the topology and recomputing vertices and edges from the moved surfaces is the usual way of offsetting a boundary model when its topology does not change. The concept is from general knowledge and no particular source was consulted for it.
- The least step onto several tangent planes is the minimum-norm solution of an underdetermined linear system (the Gauss–Newton step with a pseudo-inverse), standard numerical analysis from general knowledge. The circle through three points as the meeting of their bisecting planes is elementary geometry.
- Hollowing as the body less its inward offset is the ordinary definition of a shelled solid, from general knowledge. Pushing the cavity out through the open faces so that the cut is clean is my own choice.
- Test values: volumes and areas of boxes, cylinders, cones, spheres and tori, the growth of a polygon's area by its perimeter times the distance and the distance squared times the sum of the tangents of half its turning angles, and the Steiner formula as before, all by hand.
- Not consulted for any of this: OpenCASCADE, truck, Fornjot or any other kernel's source code, and no Parasolid material other than the public XT format reference.

## Fable · lofts, part turns, spline profiles and mass round a torus (milestone 5)

- Skinning. Interpolating the control points of section curves that share a degree, a knot vector and weights, column by column, with parameters from the distances between sections and knots by averaging, is the skinning and global interpolation of Piegl and Tiller, *The NURBS Book* (sections 10.3 and 9.2.1). The concepts and section numbers are from memory. The book was not opened and no code from it or from any implementation was used.
- The rational quadratic ring of nine poles for a circle or an ellipse, on a square or parallelogram about it with weights 1 and √½, is the standard construction from the same book (section 7.5), from memory. That it holds for any pair of conjugate half-diameters follows because an affine map of a rational curve is the curve of the mapped poles.
- Reversing a spline by reversing its poles and weights and mirroring its knots is elementary and from general knowledge.
- Seam alignment. Starting each section at the angle that maximises `A·A″ + B·B″` for its turned half-diameters, in closed form by one `atan2`, is my own derivation. The fold test (the wall must move on through the plane of each of its rings) is my own, from the identity `(Su × Sv)·(Su × N) = |Su|² (Sv·N)` for a ring with normal `N`.
- Part revolves and spline sides: the topology is worked out by hand from the orientation rules already in ARCHITECTURE.md. Test values use the centroid theorems of Pappus and Guldinus, from general knowledge.
- Mass properties of faces whose loops go round both ways of a torus: cutting the face open into a patch and accounting for the two matching sides by whole turns is my own derivation from Green's theorem. The test uses the Villarceau circles of a torus (the two circles in which a doubly tangent plane through the centre cuts it), classical geometry from general knowledge, and that a circle turned about the axis sweeps the surface evenly.
- Not consulted for any of this: OpenCASCADE, truck, Fornjot or any other kernel's source code, and no Parasolid material other than the public XT format reference.

- Astra, contact curves. Public April 2008 XT reference printed pp. 44–48 and 62–65 for ordered charts, limits, contact indices and signed offsets. Contact line and circle recovery is derived from those constraints. No model of the unspecified boundary surface away from tangency is used.

- Astra, direct surface curves and profile tests. The same public XT April 2008 reference, printed pp. 23, 36–39, 52–53, 80–81 and 91 for geometry ownership, parameter curves and periodicity. The polynomial path of ellipse centres and radii, rational control net and analytic cross-section checks are original.

- Astra, STEP parameter splines. Reused the public Truck input module cited above for PCURVE as a 3D curve choice, and its definitional representation. The UV control hull check uses the same positive-weight property as the XT checker. External acceptance under the chosen schema labels has not been established.

- Astra, STEP section masters. Used the previously logged NURBS Book concepts of tensor products and homogeneous coordinates, with OpenKernel curve evaluation. The plane–torus branches follow by intersecting a meridian circle with the section height. All section inputs and integrals are original.

- Astra, additional revolutions. Public April 2008 XT reference printed pp. 74–76 for the spin axis, oriented radial frame and limits at the poles. Used the previously cited Truck input module for the STEP angular and profile parameter order. Circle reductions and input variants are original.
- Astra, implicit B-surface ranges. Public April 2008 XT reference cited above, printed pp. 70–72 (record 125). The adapter solves the endpoint knot insertion equations in reverse in homogeneous coordinates using the previously logged NURBS Book concepts. Synthetic clamped patches, continuation formulas and test cases are original.
- Astra, STEP bounded spline segments. Uses the knot insertion and rational weight concepts already logged for The NURBS Book and the core's insertion method. The two-piece seam join scales the second set of homogeneous coordinates by a constant to share the endpoint weight. Test cases are original. STEP syntax uses the already logged Truck spline references.
- Astra, bounded faces on XT swept surfaces. Public April 2008 XT reference, printed pp. 73–74, for the section and unit direction. Used the previously logged rational circle and tensor-product concepts. The projected range bounds, equivalent nets, tests and lateral area integrals are original.

### Astra · STEP length conversions

Open CASCADE Technology, public V7_8_0 tag, LGPL with the OCCT exception.
Consulted through the public GitHub repository for concepts and STEP
entity field order only. No code copied and no runtime dependency.

- [Conversion-based length unit](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/RWStepBasic/RWStepBasic_RWConversionBasedUnitAndLengthUnit.cxx) for the composite entity, label, factor and dimensional exponents reference.
- [Length measure with unit](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/RWStepBasic/RWStepBasic_RWLengthMeasureWithUnit.cxx) for the value and referenced unit.
- [STEP unit context](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/STEPConstruct/STEPConstruct_UnitContext.cxx) for length scaling, inch-to-millimetre factors and uncertainty. Used the existing public Truck reference above for global unit assignment.

### Astra · STEP bounded curve input

Open CASCADE Technology V7_8_0, public GitHub, LGPL with OCCT exception.
Consulted for format concepts only. No code copied.

- [STEP trimmed curve record](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/RWStepGeom/RWStepGeom_RWTrimmedCurve.cxx) for the six fields and preference labels.
- [STEP to geometry conversion](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/StepToGeom/StepToGeom.cxx) for parameter units, direction of travel and periodic endpoints.
- Astra, XT non-clamped rational boundaries. Same public XT reference, printed pp. 70–72, and previously logged NURBS Book knot insertion concepts. Derived the in-place domain restriction and uniform quadratic test net independently.

### Astra · STEP analytic offset exchange

- [OCCT V7_8_0 STEP offset surface record](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/RWStepGeom/RWStepGeom_RWOffsetSurface.cxx), public LGPL with OCCT exception, for the basis, signed distance and logical self-intersection flag. The public StepToGeom module cited above confirms conversion using the file length unit. Used for concepts only. Derived the equivalent analytic surface equations from the OpenKernel frames and the public XT normal conventions already logged.

### Astra · Additional exact rolling contacts

Public April 2008 XT reference, printed pp. 57–65 and 80, for cone,
sphere, torus, rolling-ball parameter direction and signed offsets.
Derived the coaxial contact projection, meridian examples, areas and
volumes independently. Uses the existing OpenKernel analytic surfaces.

### Astra · M5 exchange and STEP angular units

- XT ruled and twisted test nets use the already logged public XT
  reference, NURBS Book concepts and OpenKernel rational geometry.
  Station polynomials, volume and moment integrals and radial cuts are
  original. STEP extrusion uses the Truck references logged above.
- Public OCCT V7_8_0 [conversion-based plane angle unit](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/RWStepBasic/RWStepBasic_RWConversionBasedUnitAndPlaneAngleUnit.cxx) and [plane angle measure](https://github.com/Open-Cascade-SAS/OCCT/blob/V7_8_0/src/RWStepBasic/RWStepBasic_RWPlaneAngleMeasureWithUnit.cxx), LGPL with OCCT exception. Consulted for entity field order. The StepToGeom module linked above supplies the angle scaling concept for cone half-angles and conic parameters. No code copied.

- Astra, XT header keywords. Public April 2008 XT reference, printed pp. 13–17, for the three parts, printable bytes, keyword syntax, escape sequences and physical line wrapping. Examples are original.

- Astra, conical STEP sections and XT weight refinement. Derived the conic axes by substitution into the cone equation and the mass tests by subtracting a cone over the elliptical cap. The bounded homogeneous subdivision uses the previously logged NURBS Book knot insertion concepts and public XT record 125. All test nets and equations are original.

- Astra, tolerant STEP traces. The public Apache-2.0 Truck input module logged above supplies surface curve and associated PCURVE record conventions. XT tolerance and trace semantics use the same public reference, pp. 23–24, 48–49 and 52–53. The mapping to one STEP uncertainty is an OpenKernel policy. The test cases adapt our own tolerant block, displaced quadratic and cylinder rim tests.

- Astra, implicit STEP knot families. Reused the public Truck input module above for simple and complex spline entity forms and the public OCCT V7_8_0 StepToGeom module above for parameter origins, spacing and endpoint multiplicities. The asymmetrically weighted rectangular test surfaces and polynomial lines are original.

- Astra, angular parameter splines. Previously logged public OCCT V7_8_0 StepToGeom for angular and axial unit conventions. The cone azimuth sign follows from reversing its axis about a fixed reference direction. Tests adapt our quarter-cylinder fixture.

- Fable · performance of booleans and exact sections of spline surfaces (milestone 6). The convex hull property of B-splines with positive weights and the variation diminishing property (a spline changes sign no more often than its control values do) are standard results, recalled from The NURBS Book's chapters on B-spline and rational curves and from de Boor's *A Practical Guide to Splines*; neither book was opened, so no section numbers are given. Extracting a curve of constant parameter from a surface follows from the tensor product form, also from memory of The NURBS Book. The test for a plane cutting a spline surface along such curves (weighted heights that are a product of two factors), the line and spline surface search from kept samples, the curvature bounds on face boxes, the distance ranges of surfaces over boxes, and the single finding of a path corner's side in the outline crossing count (in the spirit of simulation of simplicity, Edelsbrunner and Mücke 1990, known by reputation, not consulted) are own derivations. Basis functions by the Cox–de Boor recurrence and their derivatives from the values one degree down are the standard formulas (The NURBS Book, chapter 2, from memory); the code is written afresh. No kernel source was consulted.

- Fable · published timings of other kernels (milestone 6). Two web searches on 2026-12-14 for published boolean timings of Parasolid and of OCCT. Read: the search engine's summaries and quoted excerpts only. Named in them: Siemens' public Parasolid release highlight posts on blogs.sw.siemens.com (no timings in them, pages not opened), and the public post [why boolean operations are so sloooooow](https://opencascade.blogspot.com/2008/12/why-boolean-operations-are-so-sloooooow.html) on the Open CASCADE notes blog (figures quoted in BENCHMARKS.md from the excerpt, page not opened). Nothing was taken from either for the code.


- Fable · tessellation on several threads and faster triangulation (milestone 6). Threads are `std::thread::scope` from the Rust standard library; handing out work from a shared counter and putting results back in input order is common practice, written afresh. Putting points into an incremental Delaunay triangulation in an order that goes from coarse to fine is the idea behind biased randomized insertion orders (Amenta, Choi and Rote, "Incremental constructions con BRIO", 2003), known by reputation and not consulted; the order used here, a grid at halving spacings walked back and forth, is our own and is not random. The exact orientation test stays Shewchuk's approach as logged for the triangulator (error-free sums and products, "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric Predicates", 1997, from memory): the short way through two exact products when the coordinate differences have no rounding error is the first step of his adaptive test, rewritten from the idea, with his public code not opened. Lazy preparation of booleans and array bookkeeping (d6c7105, 901a429) are own engineering with no outside source. No kernel source was consulted.

- Fable · lofts through spline sections (milestone 5 leftover). Making section curves compatible before skinning (one degree, one knot vector) is the standard preparation described in The NURBS Book, section 10.3, recalled from memory and not opened. Degree raising is not the book's algorithm: the control points of the raised curve are solved for by collocation at the Greville abscissae of the knot vector with every multiplicity increased, which is well posed by the Schoenberg–Whitney theorem and needs no pivoting because such collocation matrices are totally positive (de Boor, *A Practical Guide to Splines*; de Boor and Pinkus 1977 for elimination without pivoting; both from memory). Clamping by knot insertion at the ends of the range and skinning rational sections in homogeneous coordinates are standard (The NURBS Book, chapters 5 and 10, from memory). The area vector of a closed polygon for the plane and sense of a section is Newell's method, common knowledge. The alignment rule beside a spline is our own. No kernel source was consulted.

- Fable · sweeps along a path (milestone 5 leftover). The frame that carries the section is the rotation-minimising frame computed by the double reflection method of Wang, Jüttler, Zheng and Liu, "Computation of Rotation Minimizing Frames", ACM Transactions on Graphics 27(1), 2008, written from memory of the published method (two reflections per step: in the bisecting plane of successive points, then in the plane that aligns the tangents); the paper was not opened and no code of theirs was seen. The sweep as a skinned surface through instances of the section, with instances added until a deviation test passes, is the approach of The NURBS Book, section 10.4 (swept surfaces), from memory. The volume checks in the tests use Pappus's theorem and its extension to space curves (a flat figure moved square to the path of its centroid sweeps its area times the length of the path), common knowledge. No kernel source was consulted.

- Fable · weighted mass (Astra's request). The names of the density attributes (`SDL/TYSA_DENSITY`, `SDL/TYSA_REGION_DENSITY`, `SDL/TYSA_FACE_DENSITY`, `SDL/TYSA_EDGE_DENSITY`, `SDL/TYSA_VERTEX_DENSITY`) and their field layout are as Astra took them from the public April 2008 XT reference, printed pp. 123–127, and are read here from `xt/src/attribute.rs` and `xt/tests/material.rs`; the reference itself was not reopened for this. How the densities combine into a mass is an openkernel rule, stated in ARCHITECTURE.md §6.3, and is not taken from any vendor documentation. The parallel axis rule and the inertia of a block, a plate, a rod and a cylinder used in the tests are textbook mechanics.

- Astra · Onshape referee, 2026-12-14. Amy's authorisation for black-box tests on original synthetic primitives, Onshape public REST [documentation](https://onshape-public.github.io/docs/) and [API definitions](https://cad.onshape.com/glassworks/explorer/) for transport and exchange only. Compare observations on our fixtures against the public XT reference above. No kernel internals or SDKs.
- Astra · REST details from the [public OpenAPI description](https://cad.onshape.com/api/openapi) v17, [authentication](https://onshape-public.github.io/docs/auth/apikeys/), [translations](https://onshape-public.github.io/docs/api-adv/translation/) and [limits](https://onshape-public.github.io/docs/auth/limits/). Public XT pp. 11–17, 87–89 and 103–106 plus observations of our own sphere, cylinder and block through the authorised service. The 80-column markers, version 12 attribute layouts and two additional opaque definition identifiers are file data observations. No vendor code, SDK or exported file included.
- Astra · Cone convention. Public April XT pp. 57–58 and 80, the generated 20/10 mm frustum through both exchange paths and the authorised Onshape version 12 return from its STEP input. Conversion follows by substituting the opposite axis and negated longitude, then reversing the natural sense. No other implementation consulted.

- Astra · Path sweep exchange and weighted mass tests use OpenKernel's own along.rs, loft.rs and material.rs fixtures and previously logged Pappus volume and area formulas. The proposed homogeneous multiplier follows from differentiating a product at both ends. Bore and chamfer measurements use only our original solids through the same public REST endpoints.

- Astra · Independent synthetic constructions via the Onshape public [Part Studio API guide](https://onshape-public.github.io/docs/api-adv/partstudios/) and [FeatureScript standard library reference](https://cad.onshape.com/FsDoc/library.html) for calls from REST only. No vendor source, binaries, SDK or private APIs. The independent formulas and dimension choices are our own.

- Fable · offsets of spline surfaces (milestone 4 leftover). That the offset of a spline surface is in general not a spline, and is approximated by fitting to sampled offset points with knots added until a tolerance is met, is the long-published approach to offset surfaces (surveyed in Piegl and Tiller, "Computing offsets of NURBS curves and surfaces", Computer-Aided Design 31, 1999, and Maekawa, "An overview of offset curves and surfaces", same volume; both known by reputation, neither opened). The fit itself is tensor-product interpolation at the Greville sites, well posed by the Schoenberg–Whitney theorem and solved without pivoting as already logged for degree raising (de Boor, from memory). Trying the surface's own knots and weights first, keeping a direction that is already exact, the refinement rule and the fold test by comparing normals are our own. Carrying a surface on as the polynomials of its end spans is a direct consequence of the piecewise polynomial form. The volume and area checks use Steiner's formulas for a parallel curve (area A + L d + π d², length L + 2π d), textbook geometry. No kernel source was consulted.

- Astra · The ten numerical baselines are observations of our own independent fixtures via the public REST and FeatureScript references logged above. Spheres, booleans, fillets, revolved sketch, high volume accuracy and unit-density inertia are public service calls only. The lens checks follow by integration of circular disks with three-point Gauss quadrature. Compact numeric XT spellings follow the public 12006 example.

- Fable · circles beside splines in a loft. That the standard quadratic circle is smooth as a curve but only continuous in its weighted points at its double knots is a well-known property (The NURBS Book, chapter 7, from memory). The cure, multiplying each quarter's weighted points by one positive quadratic with Bernstein coefficients 1, 2 − cos(half the arc), 1, was proposed by Astra in COORDINATION.md and follows from differentiating the product at both ends of the arc; the product of two Bernstein polynomials and dropping the shared control point of two segments that join with one slope are textbook identities. No kernel source was consulted.

- Astra · Rational cylinder compared to independent Onshape cylinder. Public XT pp. 67–72 for control nets and optional extension fields. The returned 12006 record on our loft repeats the original parameter intervals and boundary codes, a no-op extension. Only measurements and an original regression test are retained.

- Astra · Tilted pointed cone, our own generated fixture through the same authorised service. Public XT record 17, record 70 and attribute definitions. Onshape version 12 emitted a null sense on the apex vertex loop, and an import of the same test with just that one field changed succeeded. Its STEP return used a numbered list and attached a field to the isolated fin. No returned files are committed.

- Fable (second session) · chamfers and the cone convention, 2026-12-14. Chamfers: a flat joining lines a given distance from an edge across each face is the ordinary meaning of the word in drafting; the tool-and-boolean construction follows our own blends, and the test values (prisms, the volume three prisms share at a corner, Pappus's theorem for a rim, the law of sines for the distance-and-angle form) are worked by hand. The cone: Amy authorised Onshape as a black-box referee on 2026-12-14. I uploaded one generated frustum (our own STEP output, radius 20 mm to 10 mm over 30 mm) to a new public Onshape document through its public REST interface, using Astra's `onshape-referee` module, and read the Parasolid text it exported (version 12.0 format) for the cone record (type 52), the face on it (type 14) and the two circles (type 31). Those four records are quoted in COORDINATION.md and ARCHITECTURE.md §8. Nothing else of the file was used, the file is not in the repository, and no Parasolid documentation beyond the public XT reference already logged was consulted. The formula the core now uses is the one consistent with those records and coincides with the STEP `CONICAL_SURFACE` definition (ISO 10303-42, as already used by Astra's STEP adapter).

- Astra · Spline diagnostics. Used the public [FeatureScript standard library reference](https://cad.onshape.com/FsDoc/library.html) for evaluating tangent planes on the imported synthetic cylinder via REST. The panel split follows from the rational surface denominator varying along a knot span, using the kernel's existing eight-point Gauss rule. The control comparison is the same cylinder measured independently in Onshape. Multipart XT indexing and benchmark are original implementation work.

- Astra · 120° frustum sector. Generated profile and revolution, independently sketched and revolved with Onshape's public FeatureScript calls as logged above. Both measurements are from synthetic geometry only. The volume is a third of a frustum, with two trapezoids added to a third of the full surface area.

- Fable · blends of ring edges between faces of any kind (milestone 4 leftover). The rolling ball blend as the envelope of a ball whose centre runs along the curve a radius from both faces, with circular arcs between the two curves of touch, is the standard definition (surveyed in Vida, Martin and Varady, "A survey of blending methods that use parametric surfaces", Computer-Aided Design 26, 1994; known by reputation, not opened). A circular arc as a quadratic with weights 1, cos of half its angle, 1 is from The NURBS Book, chapter 7, from memory. Finding the centre by Newton steps on two distances and a plane across the edge, fitting the arcs along the edge with the surface fit already logged, the tests for a ball that does not fit, and making the change with one ring edge and one face and no boolean are our own. The volume check carries the corner outside a quarter circle round the path of its centroid (Pappus, extended to a flat closed curve by its total turning of one whole turn), textbook geometry. No kernel source was consulted.

- Astra · Referee operations. Public Onshape [FeatureScript library](https://cad.onshape.com/FsDoc/library.html) for opOffsetFace with moveFaces and offsetDistance, plus the already logged public Boolean and fillet calls. The independent checks use spherical caps, volumes of revolution and the perpendicular distance between two lines. No external implementation.

- Astra · Paged XT writer links and repeated-write measurement. Original work using our own writer indices and generated tiled cube. The blend exchange test uses the existing lobed spline fixture in crates/step/tests/skin.rs. No new external source.

- Astra · Fitted exchange timings and slice integrals. The prism is the generated spline from our STEP tests. Extrapolated chord measurements follow the existing model blend tests. The parallel area and length formulae come from integrating a complete turn of the normal. Sector moments use elementary polar integration and the three-point Gauss rule used for our lens. No new external source.

- Fable (second session) · cuts through an apex or a pole, 2026-12-14. That a plane through the apex of a cone meets it in two generators, and a plane that cuts every generator in an ellipse, is the classical theory of conic sections (Apollonius; any analytic geometry text); the centre and half-axes of the ellipse and the directions of the generators are worked by hand from the cone's formula in ARCHITECTURE.md §4 and checked in `crates/geom/src/intersect.rs` against points of both surfaces. Putting a sample of an edge exactly at a pole, taking a face that closes over a pole as far as the pole, and sorting the pieces round an apex by the cone's axis are our own. The test values are a cone's volume and slant area, the segment of a circle, the cap of a sphere (π h² (3r − h) / 3) and the lens of two equal spheres, textbook mensuration. No kernel source or vendor documentation was consulted.

- Fable · sweeps round closed paths (milestone 5 leftover). That a rotation-minimising frame carried round a closed curve comes back turned by an angle, and that the angle may be spread along the curve to close the frame, is noted in the paper already logged for the frame (Wang, Jüttler, Zheng and Liu 2008, from memory, not opened). Spreading it in proportion to the parameter, evaluating the frame anywhere by one reflection step from a stored station, and keeping the section's own knots and weights round the ring are our own. The checks use the volume and area of a torus and Pappus's theorem as before. No kernel source was consulted.

- Fable (second session) · joining edges round one circle or ellipse after a boolean, 2026-12-14. Own engineering on the existing join of straight edges: two conics are one when centre, radii and axes agree, and a piece of the other curve is measured round the first by following it in quarters. That bodies cut apart and united again should come back with the faces and edges they had is the behaviour a user of any solid modeller expects; the counts tested are those of our own primitives. No kernel source or vendor documentation was consulted.

- Fable (second session) · enquiries (point in body, ray, nearest point), 2026-12-14. Counting the crossings of a ray for point in solid is the classical test (Jordan curve theorem; in every solid modelling text) and was already the boolean's. The nearest point of a face as either the foot of a perpendicular inside the face or a point of its boundary is elementary calculus (a least distance is at a critical point or on the boundary); that the quadrics and the torus have one foot that is a minimum is worked by hand. Gauss–Newton with step halving is the standard damped least-squares iteration (any numerical optimisation text, e.g. Nocedal and Wright, from memory), and golden section search is Kiefer's classical method, as already used in `crates/geom/src/intersect.rs`. Ordering by distance to bounding boxes and stopping when a box is further than the best found is ordinary branch and bound. The point to triangle distance in the test is the textbook case analysis. The names `Probe`, `Enclosure`, `RayHit` and `Nearest` and the shape of the interface are our own; no Parasolid interface documentation was consulted for them. No kernel source was consulted.

- Fable (second session) · distance between bodies, clash, splitting, patterns and mirrors, 2026-12-14. Alternating between the nearest points of two sets is von Neumann's method of alternating projections, known from memory; that it creeps between nearly parallel sets and is sublinear where they touch is a well-known property of it, and moving both points together by damped Gauss–Newton steps is the remedy chosen here, written afresh. The small linear solve is Gaussian elimination with partial pivoting. Splitting by a half-space block, and patterns and mirrors as unions of transformed copies, are compositions of our own booleans and transforms. Test values: distances between spheres, skew cylinders (the common perpendicular less the radii) and a torus and a sphere on its axis are elementary; volumes are those of blocks, a spherical cap and Pappus's theorem for the torus. No kernel source or vendor documentation was consulted.

### Astra · Local referee and annual call budget

Amy authorised [cadquery-ocp binary wheels](https://pypi.org/project/cadquery-ocp/)
as a black box. Used version 8.0.1.1.0 on CPython 3.12 to construct and
measure synthetic solids and read generated STEP files. Only runtime API
signatures and outputs were used. No OCCT source read or copied for this
work. The earlier STEP source entries above remain part of the history.
The test dependency is isolated from the Rust workspace.

Onshape's public [API limits](https://onshape-public.github.io/docs/auth/limits/)
and [Developer settings](https://cad.onshape.com/help/Content/Plans/my_account_developer.htm)
describe the separate endpoint limits and annual allowance, the chargeable
response codes and the account usage display.

- Fable (second session) · imprint, 2026-12-14. Cutting the faces of one body along where another meets them without changing its shape is the boolean of this kernel stopped after its split stage; the idea of an imprint is general solid modelling vocabulary. Test counts are worked by hand and checked against the Euler–Poincaré formula. No kernel source or vendor documentation was consulted.

- Astra · Plane splits, rejoining and spherical caps. The four generated fixtures use our split and boolean APIs. Compared them with binary cadquery-ocp using only public runtime calls. The change of sphere frame follows from the fact that every planar cut of a sphere is a latitude about the plane normal. Confirmed by changing only the sphere placement in a synthetic test file. No new external source.

- Astra · Mirror, linear pattern and imprint. Independent constructions using the same binary cadquery-ocp wheel. The expected disc area and centre follow from the intersection of a plane and a sphere. No kernel source read.

- Astra · Reverse STEP. Used the installed binary cadquery-ocp 8.0.1.1.0 STEP writer as a black box on the 23 generated test solids and inspected only the resulting Part 21 data. Derived the latitude and meridian lifts, seam removal and orientation from our existing surface derivatives and topology rules. The band in crates/step/tests/periodic.rs is hand-written. No OCCT source consulted or copied.

- Fable (second session) · crossing curves of intersection, 2026-12-14. Equal cylinders whose axes meet share two ellipses that cross at the two points where the cylinders touch; this and the volume `16 r³ / 3` of their common part (the Steinmetz solid, `16 r³ / (3 sin t)` at an angle `t`) are classical results found in any calculus text. Finding the crossing points by cutting one conic with the plane of the other is elementary geometry. The other expected volumes in `crates/model/tests/touching.rs` are worked by hand (Pappus's centroid theorem for the half tube). No kernel source or vendor documentation was consulted.

### Codex Performance · AP242 B-rep exchange

The installed binary cadquery-ocp 8.0.1.1.0 wrote a generated 1 × 2 × 3
box with the AP242DIS option. Used only the resulting Part 21 schema
identifier, protocol name, year and application context. Geometry and
product relationships use OpenKernel's existing STEP subset. No OCCT
source or vendor materials consulted.

### Codex Performance · repeated queries and tessellation

The median split of axis-aligned boxes and best-first traversal by
distance are standard spatial search techniques, implemented here
from general knowledge using Rust's standard library. The face order
and tolerance rules are those of the existing linear scans. Benchmarks
use our own tiled cube. Sharing immutable edge points between scoped
workers is original engineering.

For performance context only, searched for published CAD ray and
tessellation figures. Consulted the [LIRIS thickness study](https://liris.cnrs.fr/Documents/Liris-6671.pdf#page=5),
figures 7 and 10, on trimmed patches and GPU ray tracing. No code
consulted or adapted.

- Astra · Closed sweep exchange and offline schema checks. Used OpenKernel's
  own circle sweep, spline closure tests and STEP point-bound convention.
  The local binary cadquery-ocp-novtk 8.0.1.1.0 wheel supplies the same
  public STEP calls without visualization. Only runtime calls and generated
  test data were used.

## Orion · blends, booleans, offsets (2026-12-15)

- Straight blends beside cylinders: the circle of given radius tangent to
  a line and a circle, or to two circles, found by intersecting the curves
  moved by that radius. Elementary plane geometry from general knowledge,
  original code. No kernel source consulted. OCCT run only as a binary
  black-box referee through `onshape-referee/occt.py`.

### Codex · AP242 tessellated surface sets

- [ISO 10303-42:2021, geometric model schema](https://steptools.com/stds/smrl/data/resource_docs/geometric_and_topological_representation/sys/6_schema.htm), public EXPRESS definitions §§6.4.52, 6.4.56, 6.4.69–70. Used the representation context, coordinate and triangle fields and index constraints. The writer and fixtures are original. No kernel implementation consulted.

### Codex · chamfers, pinched solids, shell and spline ranges

- Original geometry and tests using the local rolling-ball, offset and XT models. The setback on a cylinder comes from the elementary chord formula. Compared the D-bar's volume at two setbacks with local OCCT via cadquery-ocp 7.9.3.1 as a black box. No kernel source or Onshape access.
- The polynomial continuation uses the same end-span construction as the rational reader, with three Cartesian components. No new XT reference material.

### Codex · AP242 form tolerances and XT elliptical revolutions

- [CAx-IF Recommended Practices for PMI, 4.0.8](https://www.mbx-if.org/home/wp-content/uploads/2024/06/rec_pracs_pmi_v408.pdf), §§6.1–6.4. Used public entity relationships and tolerance names. Tested a synthetic cylinder via local OCCT XCAF as a black box. No kernel implementation consulted.
- Ellipse revolution uses the existing public XT spin record and rational conic construction. The projected half-width is the amplitude of the two radial components. Volume and area checks use Pappus with numerical integration of ellipse speed.

### Codex · More AP242 face tolerances

- [CAx-IF Recommended Practices for PMI, 4.0.8](https://www.mbx-if.org/home/wp-content/uploads/2024/06/rec_pracs_pmi_v408.pdf), table 11. Used the entity names and absence of a datum requirement for roundness and surface profile. Checked the cylinder with the local STEPCAF binary.

### Codex · Hyperbolas and clipped D-bar rims

- [ISO 10303-42:2021, geometric model schema §4.5.28](https://www.steptools.com/stds/smrl/data/resource_docs/geometric_and_topological_representation/sys/4_schema.htm), hyperbola placement, axes, and parameter direction. The finite quadratic construction follows from the hyperbolic sum identities. The arc exit test uses projection onto the end plane. Synthetic D-bars were measured through the local OCCT binary only.

### Codex · Primary datum exchange

- [CAx-IF PMI 4.0.8](https://www.mbx-if.org/home/wp-content/uploads/2024/06/rec_pracs_pmi_v408.pdf), datum feature relationships and §6.9 datum systems. Checked both orientation tolerances, the shared identifier and the three face locations using the local STEPCAF binary on a synthetic block.

### Codex · Off-axis plane cuts of a ring torus

- [ISO 10303-42 geometry](https://www.steptools.com/stds/smrl/data/resource_docs/geometric_and_topological_representation/sys/4_schema.htm), surface curve and intersection curve constraints. For a cut at distance d, the lateral coordinate squared equals (ρ − d)(ρ + d) at radius ρ. Substitution of the meridian half-angle resolves the single-oval case.
- [ISO 10303-42 geometric models](https://www.steptools.com/stds/smrl/data/resource_docs/geometric_and_topological_representation/sys/6_schema.htm), Boolean operands, CSG solid and half-space agreement. [Merged AP schema](https://www.steptools.com/stds/stp_aim/html/t_csg_shape_representation.html), CSG representation items and protocol coverage.

### Codex · Kerf Boolean identities

- [Amy Zhou, Kerf](https://github.com/amywork777/kerf/tree/6a45def3b54f95133c4abbfec4bf206fafc6e64d/crates/kerf-brep), MIT or Apache-2.0 per the inherited Cargo workspace license. Reviewed planar classification and the robustness suites in `tests/readiness_robustness*.rs`. Adopted the ideas of deterministic pairs, scale variation, translation and inclusion–exclusion. OpenKernel generates its own tilted pairs and also checks first moments after subtraction and operand reversal. No source copied.

### Codex · Multi-tool Booleans

- [Amy's Keel](https://github.com/amywork777/keel/tree/6029910a1bad0b173c75398b6eb46001e545ace7), behavior of batched and sequential tools in `tests/test_keel.py`. Amy's private Datum reference at `8dc0d234`, ideas for checking the measurements of counterbores and cuts. Neither project declares a license. Used only behavior and test concepts with Amy's permission. No code, assets, bindings or usd-brep implementation used. The balanced reduction is original Rust over OpenKernel's pairwise Boolean.

### Codex · NURBS sampling

- [TRELLIS NURBS fork](https://github.com/amywork777/trellis-nurbs-share/tree/afbdbe5fa1194a01495e6a3715ed9557169ecefd/trellis/modules/nurbs), MIT, Microsoft copyright notice in the repository license. Reviewed the tensor evaluation and basis cache in `surface.py` and `basis.py`, boundary sampling in `adjacency.py`, seam diagnostics in `continuity.py`, and the sampling tests. Used the ideas of caching basis values and evaluating rectangular grids in batches. OpenKernel reuses homogeneous rows within one span and one block of columns. Original Rust, no Python code or third-party submodules imported.

### Codex · Ring torus crossings

- [Kerf line–torus and polynomial routines](https://github.com/amywork777/kerf/tree/6a45def3b54f95133c4abbfec4bf206fafc6e64d/crates/kerf-geom/src/intersect), Amy Zhou, MIT or Apache-2.0 per Cargo. The line–torus quartic motivated a thin-tube regression. OpenKernel centres the line, partitions the quartic using its cubic derivative, and brackets zeros using signed distance. No solver code copied.

### Codex · NURBS seam measurements

- The same [TRELLIS boundary and continuity modules](https://github.com/amywork777/trellis-nurbs-share/tree/afbdbe5fa1194a01495e6a3715ed9557169ecefd/trellis/modules/nurbs) inspired sampled seam diagnostics. The Rust implementation checks both directions, samples the combined knot partition, compares unoriented tangent planes and reports worst sampled errors. No curvature claim or control-point projection.

### Ref-mining · NURBS second derivatives and curvature

- [TRELLIS NURBS](https://github.com/amywork777/trellis-nurbs-share/tree/afbdbe5fa1194a01495e6a3715ed9557169ecefd/trellis/modules/nurbs), MIT, Microsoft. The curvature outputs in `surface.py` and `continuity.py` are placeholders. Used the diagnostic goal only. The implementation differentiates OpenKernel's own homogeneous tensor product and applies the product rule to weight times position. No code copied.

### Ref-mining · Line against a cone

- [Amy Zhou, Kerf line–cone](https://github.com/amywork777/kerf/blob/6a45def3b54f95133c4abbfec4bf206fafc6e64d/crates/kerf-geom/src/intersect/line_cone.rs), MIT or Apache-2.0. Reviewed its quadratic reduction and generator cases. OpenKernel uses the minimum of the unsquared signed distance on the active half of the cone and brackets crossings on each side. Original derivation and Rust.

### Ref-mining · Patterned countersinks and thin stock

- Behavior only from [Keel](https://github.com/amywork777/keel/tree/6029910a1bad0b173c75398b6eb46001e545ace7/tests) (patterns, batch vs sequential cuts) and Datum `8dc0d23403c40934982b2decbcf6606588d5c798` (`src/rebuild/hole.test.ts` and `pattern.test.ts`, included angle and pattern count). Neither declares a permissive license. No usd-brep code, bindings or fixtures reused.
- [Kerf robustness tests](https://github.com/amywork777/kerf/tree/6a45def3b54f95133c4abbfec4bf206fafc6e64d/crates/kerf-brep/tests), MIT or Apache-2.0, suggested varying aspect ratio and checking chains. Independent geometry and analytic measurements.

### Exchange performance and shared pools

- Original synthetic cases using OpenKernel's tiled cube and a bored plate. Compared in-memory STEP transfer and meshing against the local cadquery-ocp-novtk 8.0.1.1.0 binary through its public Python interface only. The same STEP bytes go to both readers. No OCCT implementation or vendor source consulted.
- [Rayon](https://crates.io/crates/rayon), MIT or Apache-2.0, optional indexed parallel iterators. No change to public XT record definitions.

### Codex · 2026-12-15 · Variable blends, rolled openings and swept supports

- Derived the envelope of balls with linear radius from the centre velocity
  and the sphere equation. The vertex checks integrate planar slices or
  use the centroid of a spandrel. The rolled opening, conic tangency and
  torus crown regressions use synthetic solids and elementary geometry.
- XT changes use the sweep, revolution, surface curve and intersection
  records of the public reference already logged above. The test inputs
  modify our own swept rim and block fixtures. No vendor files or code.
- Boolean timings use temporary local stage timers and the existing
  generated tiled cube benchmark. No additional external sources.
- The new STEP fixtures were measured using the existing local binary
  OCCT referee. Compared individual spherical face areas with πr²/2.
  No OCCT source, Onshape requests or external design files.

### Single-body parsing and operation profiles

- Original parallel segmentation and verification using this repository's XT text reader and record layouts. No vendor implementation consulted.
- The Boolean and mesh comparisons use OpenKernel's synthetic Boolean cases and the same offline OCCT binary through public APIs. Peak memory comes from the OS child resource usage counters.

### Curved mesh density and larger XT layouts

- Derived the spherical facet bound from the distance of the sphere centre to a triangle and its circumcircle. Original geometry and tests on OpenKernel solids.
- Reused OpenKernel's existing schema readers and synthetic rational panel for parallel array decoding. The fillet, shell and spline comparisons use the local OCCT binary through its public Python API only.
- The panel mass regression uses the elementary integral and centroid of two piecewise-linear hat functions. The correction evaluates the existing Gauss rule over both sets of knot spans. OCCT provided independent measurements of the rational panels.

### Variable blends, setback corners and surviving Boolean traces

- Original rolling envelope derivation from differentiating the moving sphere equation. Straight generators, axial conic contacts and plane stops use elementary analytic geometry.
- The three-way transition uses wall distances and squared weights in a spherical triangle. Tests use synthetic OpenKernel profiles, tangent normals, volume bounds and local XT and STEP round trips.
- Surviving fin curves and spline spans are matched using OpenKernel's own topology, support definitions and knot parameters. No vendor code or external kernel data used.

### Panel error and mechanical fixtures

- The local refinement estimate comes from maximizing a quadratic interpolant on the barycentric simplex using absolute edge midpoint errors.
- Synthetic rational panels and independent triangle sampling use OpenKernel's own spline evaluation. Triangles for comparison come from the public interface of the pinned local OCCT binary. No external models or kernel sources.
- The bracket and housing dimensions are original synthetic designs. Memory measurements use individual child process resource counters.

### Trimmed panels

- Synthetic rational roofs with separable weights and exact isoparametric trim curves. The existing constrained triangulator handles the cropped face and the aperture. Only the public Python API of the local OCCT binary was used for comparison.

### Boolean contact cases

- Derived circular segment areas, spherical cap volumes and annulus samples from elementary geometry. The contact sweep uses synthetic OpenKernel solids, exact mass identities and the existing topology checker.

### Flanged adapter and heat sink

- Original dimensions, extrusion profile, bolt pattern, seal recess and volume calculations. Paired measurements use synthetic AP214 blanks and tools in the existing offline OCCT harness.

### Periodic spline bands

- Derived the ridge split and one-sided normal tests from OpenKernel's knot vectors, unwrapped face outlines and shared edge samples. Synthetic revolved and folded profiles use original geometry.

### Elliptical variable-radius blends

- Derived the centre path by intersecting offset planes and cylinders. The rolling envelope uses the existing sphere derivative identity. Independent tests use chord sums along a synthetic oblique section.

### Mixed three-radius corners

- The mixed transition uses a family of circular sections with a cubic interpolation of the side radii and zero end slopes. Derived from the existing staged corner topology. Tested on an L extrusion and its inverse, including local XT and STEP exchange.

### Drafted parts

- Original housing and cover geometry with analytical frustum volumes and inclusion-exclusion for rib crossings. Both kernels receive the same synthetic AP214 stock and tools in the local offline comparison.

### Oblique mixed corners

- Derived the centre path from an offset cylinder and translated end plane. Intersected the three cylinders with their far planes using the kernel's existing analytic sections. The L extrusion and its cavity are synthetic.

### Open spline rails

- Extended the kernel's ring solver to solve the two offset equations and their derivatives in a moving section plane. The end continuation uses Neville interpolation. Independent chord sums on a synthetic spatial spline check the radius law from both walls.

### Intersecting spline creases

- Derived the crossing split from the existing single-direction chart subdivision. The test uses a synthetic piecewise bilinear panel with nonuniform knots in both directions.

### Fan grille and vacuum fixture

- Original synthetic patterns and volume calculations. Measured using the same local AP214 stock, tools and offline OCCT binary harness as the housing benchmarks.

### Periodic variable-radius rings

- Applied a cosine law in integrated arc length to the existing rolling sphere equations. The synthetic three-lobe prism checks both orientations, seam derivatives, wall offsets and clearance.

### Spline chains

- Used the kernel's own knot insertion and degree elevation, scaling homogeneous coordinates to share the join weight. Tests split and reverse edges of the spatial rail and closed loft fixtures.

### Curved blend stops

- Replaced the planar residual for the fitted strip with the support surface's signed distance. Checked the section on a synthetic cylindrical roof and an independently bowed spline end.

### Trim and seam crossings

- Split directed trim cycles in the unwrapped parameter plane and paired successive transverse hits along each crease. The test surfaces are an original biquadratic panel with a rectangular through opening and a periodic square double frustum.

### Forked clevis and keyed coupling

- Original synthetic parts. Stock and cutter dimensions give independent volume checks using the area of circular segments and the integral of the bore profile. Both kernels received the same STEP inputs in the offline OCCT benchmark.

### Ring continuity through exchange

- Derived the symmetric knot spacing from the mean parameter used by OpenKernel's spline fitter. Checked a three-lobe ring and a cylindrical end through the kernel's own XT and STEP readers and writers.

### Rolling across wall subdivisions

- Joined compatible clamped control nets in homogeneous coordinates along the common boundary. The synthetic test compares a bowed wall tangent to a flat patch with the same pair meeting at a sharp angle.

### Tangent end contacts

- Bracketed the signed distance root using the outward orientation of the stop. An extruded quarter-circle corner exercises the two roots on the same cylinder and the limiting contact on its tangent line.

### Creases touching trims

- Tracked crossing parity separately on each side of the crease and reused existing trim vertices where cuts meet. The original panel fixtures put a triangular tip and a rectangular side on a ridge.

### Manifold, impeller and pin-fin cooler

- Original synthetic parts measured with the local OCCT binary. Independent volume calculations use the intersection of two equal perpendicular cylinders, the difference of circular sector areas and the exposed height of each pin.

### Grazing curve samples

- Located stationary trim parameters by projecting the edge tangent into the two surface directions. The circular opening touches the crease between two original chord samples.

### Unlike spline bases

- Applied the kernel's degree elevation and common knot refinement to control polygons in each direction. The chain regression joins a bilinear wall with an interior knot to a transposed rational patch of degree (2, 7).

### Stationary stop crossings

- Checked the signs of the oriented distance on the two sides of an interior stationary point. The synthetic end displaces a square along its space diagonal by a polynomial vanishing on the rim and the blend section. Increasing the displacement by 10 percent reverses the crossing.

### Repeated crease hits inside one chord

- Sampled the surface parameters independently of the edge chord tolerance. A synthetic quartic displacement produces four crossings on a straight side of a block. The test checks the four known roots and a closed mesh.

### Concentric angular grids

- Stress seed 777, bored bosses 49 and 65. Used the exact unit turning rate and constant second derivative magnitude of a circle parameterized by angle. Checked the results against the volume and area of the box with its exposed post and through bore.

### Narrow strips between rectangular rounds

- Stress seed 777, cases 5 and 6. Constructed tangent points from the box axes and the common radius, then sewed planar strips, quarter cylinders and, for all-edge rounds, spherical octants. Checked volume by summing these pieces in the original and rotated frames.

### Randomized part comparisons

- Original seeded constructions in `crates/bench/examples/part_fuzz.rs` and `onshape-referee/part_fuzz.py`. Used only the local cadquery-ocp-novtk 8.0.1.1.0 binary through its public modeling, validity and mass property calls. The historical script directory is local. No service requests or model downloads.
- Independently clipped rectangles against four half-planes and integrated the resulting polygon by signed triangle areas to check intersection disagreements. See BENCHMARKS.md for reproduction and thresholds.

### Translated offset edges

- The open tray in the extended differential run (777, case 16) moved the cavity past a vertical edge's original midpoint. Compared the directed old and new segments and checked both shallow pockets and a genuinely reversed edge.

### Weighted meridian integration

- Stress seed 777, cases 12 and 52. Independently integrated the disks and rings swept by the meridian with composite Simpson quadrature. The regression compares volume, surface area and first moments to this separate one-dimensional calculation.

### Shared parameters for cuts

- Seed 777, extended stress case 45. Both traversals of one ring produced different surface coordinates. Shared the inversion results and checked the sliced volume and area against integration along the original quadratic profile.

### Clustered straight trim crossings

- Used the convex hull of weighted Bernstein coefficients and de Casteljau subdivision on crease isocurves. Added a quartic with all four roots inside one interval between the previous probes.

### Narrow planar wedges

- Classic stress seed 9001, case 114. Looked for an interior point towards the wider end of a planar polygon, requiring clearance from every directed side. Verified the overlap against independent clipping and tested the opposite rotation too.

### Different speeds on a shared spline boundary

- Derived the knot and weight changes by substituting a fractional linear parameter into the rational basis functions. Verified the entire transformed surface at 93 samples for each of two speeds on an independently weighted multi-span wall, and tested the chain with transposed and differing bases.

### Multi-seed differential tests

- Generated all shapes from dimensions locally. Used the installed cadquery-ocp-novtk 8.0.1.1.0 binary through public shape constructors, Booleans, chamfer, mass and validity calls. Open shells use independent cutting solids in the referee. No external models or services.
- Converted each span of the uniform cubic to Bernstein form before extruding in the referee. A single unsplit edge gave a measurable off-axis centre for a threefold symmetric prism. Splitting at the knots restored symmetry at the original comparison thresholds.
- Used additivity of volume and first moments and the surface partition for transversely intersecting solids to extend the clipping check to unions. The comparison continues to report a mismatch even when clipping agrees with OpenKernel.

### Crease intersections with circular and elliptical trims

- Derived the intersection polynomial from the product of two Bernstein basis functions. Mapped each conic to a unit circle and cleared the rational denominator on each Bézier span. Noncoplanar spans use the conic plane and a spatial residual check.
- Tests use a synthetic circular hole with four prescribed contacts, a weighted chord across an ellipse's angle seam and a chord through its plane.

### Blend chains through ruled supports

- Derived the change of transverse parameter by factoring a common rational interpolation function from every control row. Tested nonuniform speed on a split block and rational weights on two rulings. Tests also reject reversed control order, unrelated weights and a bowed interior.

### Synthetic assembly exchange

- Generated parts, shared graphs and placements locally with independent part and layout seeds. Ran the existing public XT and STEP codecs. Used the installed cadquery-ocp-novtk 8.0.1.1.0 binary through its STEP reader, occurrence explorer, validity and mass property calls. No external files or services.

### Piecewise changes of speed on curved seams

- Used the independence of adjacent Bézier pieces at a full-multiplicity knot. A projected breakpoint gives a candidate affine rescaling within each piece. Lower-multiplicity knots move with the interval. The existing homogeneous comparison verifies the whole boundary.
- Tested two parabolic seams with the same interior point at parameters 0.2 and 0.5, plus an incompatible boundary that passes through the same point.

### Crease crossings on surface curves

- For a trim stored in the face's own parameter space, subtracted the crease coordinate from the matching UV control coordinate and multiplied by the homogeneous weight. Tested four prescribed roots on a weighted quartic one chart period from the base cut.

### Countersink tool classification

- Found with machined seed 777, case 1. Reproduced with a 22 mm drill setup and an 8 mm countersink mouth radius. Derived the tool volume from a cylinder plus an annular frustum and checked both operand orders at three scales.
- Both circular intersections were present before classification. An angular step along a circular edge had carried the sample beyond the apex in the axial parameter. The existing surface domains determine whether to keep halving.

### Spatial crease intersections

- Derived local rational Bézier controls by evaluating the spline blossom at repeated endpoints of each knot span. Checked all 397 spans of a nonuniform, unclamped weighted cubic at seven points per span.
- Used the positive-weight convex hull property, de Casteljau subdivision and a two-tangent Newton solve on the original curves. Tested four known contacts of two weighted space curves in both directions, a displaced near miss, a reversed coincidence and a periodic rational trim on a perforated panel. No external fixtures.

### Nonlinear seam speeds on bowed supports

- Derived the homogeneous substitution from the Bernstein basis formula. For a rational change of variable N/W in a degree p patch, the numerator basis is proportional to N^i (W − N)^(p − i). Multiplying the opposite homogeneous patch by W^(p − 1) gives matching denominator weights on a boundary with a constant-weight source.
- Tested the map in both directions on independently fitted parabolic seams, including a rejected interior discrepancy. Also ran a variable-radius chain with two bowed walls and a nonuniform quadratic parameter on one side.

### Machined part fuzzing

- Original seeded synthetic solids, dimensions and tests. Compared with local cadquery-ocp-novtk 8.0.1.1.0 through public constructors, Boolean, fillet, STEP, validity and mass property calls. Compared grouped tools with sequential cuts and extended cones with trimmed frusta. No service calls.

### Circular rim clearance

- Reproduced the failing production keyway (seed 777, index 0 in stress mode) with an 80 mm sleeve and 0.2 μm of material at the corners. Used the geometry of inscribed chords to add radial support points to the shared rim of both caps. Checked closure and all four locations. Original synthetic case and repair.

### Fabrication fuzzing

- Original, seeded synthetic parts in `crates/bench/examples/part_fuzz/production.rs` and `onshape-referee/production.py`. Used local OCCT through the public OCP constructors, operations, validity, mass and STEP interfaces only. No external CAD files or service calls.

### Grazing crease contacts

- Built quartics with known simple and repeated roots in weighted UV and spatial coordinates. The two-double-root case reproduced a missed crease on a synthetic folded panel, four spurious simple roots in the UV calculation and an exhausted spatial search.
- Derived stationary points from adjacent Bernstein coefficient differences. For two spatial curves, projected the point difference onto one tangent and differentiated the cross product of the tangents to find a common direction. Tested reversed parameterizations, displaced curves, a near miss and a mixture of contacts and crossings. No external fixtures or kernel internals.

### Paired jaw contacts

- Used the area of a circular sector less its triangle to calculate each cut. Replaced the two wall chords with arcs for perimeter and accounted for both through holes. Checked both OpenKernel and the offline OCCT measurements against this extrusion formula. The sensitivity calculation uses the seeded dimensions alone.

### Narrow curved boundaries

- Synthetic eccentric sleeve with 0.2 μm of material between a bore and the outside, including an oblique end cut. The regular rim and bore grids have 141 and 80 chords. Their unequal spacing puts a bore sample outside the rim polygon.
- Used an interval sweep and the kernel's own exact orientation predicate to locate conflicting chords on planar faces. Added samples on the original curves before numbering shared points. Verified closure, volume and mesh size on both sleeves.

### Contacts with matching curvature

- Derived the parameter correspondence of two rational Bézier spans from their endpoint weights. Substitution of k t / (1 − t + k t) multiplies weight i by k^i up to a common factor. Checked the complete weight sequence and a shared strictly monotone projection before solving the weighted control differences. Verified candidates on both spatial curves.
- Tested known triple and quadruple roots in weighted UV, spatial curves with reversed directions and different speeds, and a folded panel with a straight trimmed boundary. Included a displaced curve, a reversed coincidence and split spans for the original simple and double contacts.

### Planar loop witnesses

- The initial narrow-clearance run found 38 failed constructions in 320 stress cases. Different polygon chord grids on disjoint contours could put the point used to classify a loop across its neighbor. Ranked candidates by the smaller of their chord length and clearance to other contours. Reused that witness for orientation checks and Boolean grouping.
- Verified the volume and surface area of an annular gasket with four off-axis holes at twelve rotations using disk areas and perimeters. The minimum remaining wall is 0.2 μm.

### Cylinder traces for miter cuts

- The mitered sleeve passed direct OCCT comparisons and internal round trips. Local OCCT readback of the exported STEP assembly disagreed on volume, surface area and centroid. Supplying the cylinder parameter curve alongside the exact ellipse resolved this in the seeded cases.
- Derived the height sinusoid by projection onto the cylinder axis and used piecewise quintic Hermite interpolation with a sixth-derivative remainder bound. Tested 1,025 lifted samples per direction, checked rejection on a different cylinder and compared the solid against integrated disk areas and wall lengths. Used only public OCP calls for the external check.

### Curved clearance families

- Original synthetic parameter sets in `onshape-referee/clearance.py` and independent OpenKernel constructions in `crates/bench/examples/part_fuzz/clearance.rs`. Used the local OCCT black box for construction, validity, mass and STEP checks. Reversed the cutting order for the miter and register, built the link from a plate and two disks and formed the molded button with a recessed core.

### Trim clearance on curved supports

- Used the kernel's unwrapped face outlines to locate crossing constraints in parameter space. A chord spanning a periodic seam also appears in the adjoining period. Splits use the original edge parameters, including on reversed fins.
- Tested a cylinder cut by two oblique planes, with a 0.2 μm gap at the nearest generator, four slope pairs and four chord tolerances. The mean height is the separation of the planes along the cylinder axis. Checked volume and closure.

### Overlapping spline spans

- Restricted each rational Bézier span by bisection of a monotone coordinate, split at the overlap endpoints with homogeneous de Casteljau and elevated unequal degrees before comparing weights. Verified the original weighted quartics with independently inserted knots and reversed parameters.
- When one span has an affine coordinate, substituted the other span's rational coordinate into the polynomial using Bernstein products. Tested a parabola and a rational quartic with x = t²/(1+t) and a fourth-order contact at t = 0.43, in both operand orders. Derived from the control polygons and the Bernstein basis. No external fixtures.

### Open fans in constraint insertion

- Reproduced a missing directed edge on the enclosing triangle with the tapered hood in stress seed 777, index 22. Logged the crossed spoke and the two incident triangles. Walking from a corner in one direction can reach the exterior before seeing the required triangle. Checked the lookup against every outgoing corner edge and verified closure and volume on the original hood.

### Repeated contacts on long splines

- Built 48 joined quartic spans. Alternating positive and negative Bernstein coefficients give one fourth-order zero at the midpoint of each span. Searching the hulls first returned only 32 contacts. Tried direct solutions on overlapping spans before subdividing, keeping both search budgets fixed.

### Complete conical sections in STEP

- Derived the chart derivatives from the ellipse point and its first two derivatives. The axial coordinate is a projection. The angle is the unwrapped polar angle in the perpendicular plane. Both coordinates share the piecewise quintic interpolator for cylindrical rings.
- Tested against x² + y² = (r + s z)² at z = 0.75 x in both directions at three tapers. Checked 2,049 lifted points per trace and rejection on a displaced wall. Local OCCT readback of the exported synthetic assemblies independently checks the result.

### Oblique part families

- Generated synthetic angled plates, drilled seats and cut tapers in millimeters in `onshape-referee/oblique.py`. Built the OpenKernel equivalents in `crates/bench/examples/part_fuzz/oblique.rs` in meters. Local OCP calls only for independent construction, measurement, validity and STEP readback.
- Independently integrated height and squared height over the projected sections to obtain volume and first moments. For conical walls used the constant axial component of the unit normal to recover area from the projected annulus, then subtracted two pyramidal volumes with the same apex and elliptical or circular bases.

### Native comparison of nearly parallel blocks

- Using the public Onshape REST and [FeatureScript library](https://cad.onshape.com/FsDoc/library.html) through the existing referee for the 23 disputed synthetic block pairs only. Native cuboids, rigid rotations and Boolean operations use the original seeded dimensions. Only measurements feed the comparison.
- Onshape's public [429 response notes](https://onshape-public.github.io/docs/api-adv/errors/) define the remaining header as local to a particular endpoint and time window. The [annual limits](https://onshape-public.github.io/docs/auth/limits/) are separate. Keep the annual reserve and retain low endpoint readings across requests.

### Oblique spherical cap quadrature

- The local referee's cap STEP test compared mass in two sphere frames. Integrated circular slices of a sphere from half the radius to the north pole to verify the centroid and the axial and transverse inertia components separately. Halved the maximum panel angle on oblique spherical rings. This check was entirely local.

### Spherical rims at coordinate poles

- Reproduced lost loops when the cutting circle approached the pole of the original sphere frame. Used the common normal of parallel full circles to make all of them latitudes before grouping loops and building a Boolean result. The frame change preserves the sphere's center, radius and natural normal.
- For measurement and meshing of existing bodies, traced the loops in a temporary frame paired with the corresponding surface. Tested a band whose upper plane is 0.2 μm to either side of the pole and exactly through it. Checked the disk integral and spherical zone area, watertight meshes, XT preservation of the original surface and STEP readback in a latitude frame.

### Spherical part families

- New synthetic seeded constructions in `crates/bench/examples/part_fuzz/spherical.rs` and independent local binary OCCT calls in `onshape-referee/spherical.py`. Used public OCP constructors for spherical zones and applied common, cut or fuse as required. No external models.
- For sphere radius R the section at height z has area π(R² − z²). Integrated the section and its first moment, used lateral area 2πR times axial height, then translated the cap moments for compound parts. Clipped spherical walls and flat areas are counted separately.

### Rational quadratic contacts

- Derived a conic equation directly from the three quadratic Bézier basis functions. Dividing a point’s barycentric coordinates in the control triangle by the pole weights gives a multiple of ((1−u)², 2u(1−u), u²). The square of the middle term equals four times the product of the others. Off the plane, the signed plane distance gives a lower degree equation.
- Reused the local Bernstein product and root routines. Verified degree elevation against every homogeneous pole and checked candidate pairs on the original curves in space. The synthetic quarter circle uses (1−u², 2u, 0)/(1+u²) with a fourth-order displacement after substituting u = t².

### Two tilted spherical rims

- A sphere has no preferred poles. Chose one on the shorter arc from the first cap centre direction to the reflected second direction, balancing angular clearance to both boundaries. Counted repeated uses of the same cutting edge only once.
- For a full circle enclosing a pole differentiated longitude with atan2 and latitude with z = R sin(v). Reused the local quintic interpolation and checked its lift at quarter intervals. The original 3D circle remains the STEP master.

### Opposing cuts

- Independent synthetic disk integrals with disjoint caps along two axes. Rotated each removed cap moment independently. Used public OCCT cylinder cuts for the local second construction and rectangular stock cutters in OpenKernel.

### Native synthetic part comparison · 2026-12-15

- Onshape’s public [FeatureScript Standard Library](https://cad.onshape.com/FsDoc/library.html) for primitive and sketch constructors, B-spline curves, surface fill, extrusion, revolve, shell operations, Boolean queries, support definitions and mass measurements. Wrote an independent command interpreter from the seeded dimensions. No uploaded CAD data, kernel binaries, private documentation or vendor source.
- [Onshape response codes](https://onshape-public.github.io/docs/api-adv/errors/) and [API limits](https://onshape-public.github.io/docs/auth/limits/) for the difference between an endpoint window and an annual account allowance. Used the existing locked, metered request path and a round limit counting every attempt.
- The compatibility rules in `boolean/compat.rs` are empirical approximations from [synthetic measurements](onshape-referee/parity-2026-12-15.jsonl) and [resolution sweeps](onshape-referee/resolution-probes.csv). Native results are observations of the entire public Onshape path. The 10 μm transition applies to selected operations. It is independent of the public XT linear resolution documented above.

### Ref-mining · Native precision and holdouts · 2026-12-15

- Onshape [FeatureScript Standard Library](https://cad.onshape.com/FsDoc/library.html) for bounded distance, edge tangent lines, vertex points, transforms, centroid, area and volume queries. The original synthetic generators supply every dimension. Observations through the public interface include the behavior of Onshape's measurement functions.
- [Archived numerical observations](onshape-referee/precision-2026-12-15.jsonl) and [slot and rib sweeps](onshape-referee/web-probes.csv) from one authorized account. The measured transitions are local hypotheses. The geometric constructions and section integrals are independent OpenKernel implementations. No customer parts, vendor code, private interfaces or proprietary kernel documentation were used.

### Ref-mining · Noise and tolerant boundaries · 2026-12-15

- [Onshape FeatureScript library](https://cad.onshape.com/FsDoc/library.html) for the public transform, distance, edge, vertex, surface, length, area and volume evaluations. [Onshape response codes](https://onshape-public.github.io/docs/api-adv/errors/) for the rate window. One authorized account, synthetic inputs only. No licensed kernel code or customer geometry.
- [Earlier paired native measurements](onshape-referee/precision-2026-12-15.jsonl) for the frozen measurement thresholds, [native face and edge samples](onshape-referee/noise-detail.jsonl) for the local Boolean hypotheses and [fresh measurements](onshape-referee/noise-holdout.jsonl) for independent testing. The face integrations use Green's theorem and the divergence theorem. [Results and limits](NOISE.md).

### Ref-mining · Offline trim and measurement follow-up · 2026-12-15

- Only the previously attributed synthetic [resolution probes](onshape-referee/resolution-probes.csv), [paired observations](onshape-referee/precision-2026-12-15.jsonl), [native details](onshape-referee/noise-detail.jsonl) and [cached holdouts](onshape-referee/noise-holdout.jsonl) were used. The [replay](OFFLINE.md) describes the fitted reporting assumptions, their separation from analytic integrals and the remaining mismatches.


### Offline exchange performance and General boundaries · 2026-12-15

- macOS `sample` profiles of locally built synthetic spline-fillet exchanges
  identified nearest-grid lookup and NURBS mass integration costs. The spatial
  hierarchy and homogeneous isoparametric contraction are independent
  implementations; no external kernel implementation was consulted.
- Local OCCT public OCP APIs (`STEPControl_Writer`/`Reader`, non-manifold mode,
  face sewing, `BRepCheck_Analyzer`, `BRepGProp`) on synthetic shared-line faces,
  pinched cylinders and tangent toroidal cavities supplied interoperability
  checks. Only generated STEP and public API behavior were inspected. No
  Parasolid binaries, proprietary documents, customer geometry or Onshape calls
  were used. Cached profiles, generated fixtures and outcomes are under
  `.referee/exchange-profile/`; limitations are documented in OFFLINE.md.

### Offline curved shells, spline blends and spatial sweeps · 2026-12-15

- Independently generated periodic spline lofts, thin normal offsets, rational
  spatial rails, variable-radius fillets and multi-turn helical sweeps were
  exercised through the local kernel, reflection, meshing, XT and STEP.
  Bézier convex-hull separation and adaptive quadrature changes are independent
  mathematical implementations using the existing OpenKernel spline routines.
- Local macOS `sample` output identified the spline/spline hidden-contour search
  as a shell bottleneck. Local public OCP APIs `BRepGProp` (ordinary and
  span-aware Gauss–Kronrod integration) and `ShapeUpgrade_ShapeDivideContinuity`
  supplied diagnostic measurements of generated STEP only. Continuity splitting
  is diagnostic: its resulting topology can be invalid and is not counted as a
  successful exchange. No proprietary kernel code or documentation was read.
  Evidence is cached in `.referee/curved-ops/`; no Onshape calls were made.

### Offline rational fillets, closed 3D paths and fitting performance · 2026-12-15

- Synthetic cubic and rational rails, tapered radius laws, partial/reversed
  spatial paths and closed nonplanar sweeps extend the local controls. Spline
  basis specialization, selective knot-span refinement and rolling-ball
  convergence changes are independent mathematical implementations. No vendor
  implementation or proprietary documentation was consulted.
- A local macOS `sample` profile identified basis evaluation, surface fitting
  and mass quadrature as the slow spline-fillet paths. Existing public OCP
  STEP import, validity and mass APIs supplied independent exchange checks.
  Diagnostic continuity splitting did not resolve the strongly weighted cubic
  fillet mass discrepancies; invalid split results are not passes. Raw
  evidence and pinned builds are under `.referee/spatial-ops/`. No Onshape
  calls or credential reads were made.

### Offline tangent bores and rational mass controls · 2026-12-15

- Synthetic transformed tangent bores exposed duplicated-seam reference and
  circle/cylinder double-root failures. The fixes use topology and the analytic
  radical axis of two circles; no external kernel implementation was read.
- Local public OCP surface, pcurve, intersection, validity and mass APIs supplied
  independent measurements of generated STEP. Weighted rectangles, trimmed
  holes, boxes, spheres and tori provide analytic controls. Section integrals
  and direct knot-span surface quadrature distinguish an ordinary OCCT
  integration bias from an export error. The bounded Green/divergence integrator
  is an independent mathematical implementation on imported OCCT geometry.
  No proprietary documents, binaries, customer models or native requests were
  used. Raw evidence and rejected experiments: `.referee/bore-rational/` and
  OFFLINE.md.

### Offline broad controls and spline derivative performance · 2026-12-15

- The retained native `sample` profile of a synthetic cubic variable fillet
  identified de Boor derivative evaluation and repeated work-array copies.
  Degree/order specialization preserves the existing independent recurrence;
  first-derivative evaluation uses the same homogeneous quotient rule without
  constructing the second derivative. No external implementation was read.
- Synthetic composed shells, drafts, patterns, tangent/coincident Booleans,
  variable spline fillets and spatial sweeps extend offline checks. Local OCP
  public geometry and STEP APIs and the existing analytic oblique/spherical
  formulas provide independent controls. Inputs, profiles, complete results,
  failed launches and executable hashes are retained in `.referee/wide-perf/`.
  No proprietary kernel materials, native requests or credentials were used.
- A second local profile of the tapered-shell exchange identified unused
  second-derivative projections on traced intersection curves inside mass
  quadrature. The first-order point/velocity path uses the existing chart
  tangent equations unchanged. Independent polynomial referee controls use
  the closed-form moments of a parabolic prism and the exact area of a ruled
  saddle; both embedded quadrature rules are checked by polynomial moments.

### Offline overnight families and surface query performance · 2026-12-15

- Native `sample` profiles of synthetic cubic fillets and tapered-shell STEP
  exports show repeated nearest-point searches and unused surface partials.
  Shared normal/distance queries and point-only basis evaluation use the
  existing independent projection and Cox–de Boor recurrences unchanged.
  Exact differential controls include rational/polynomial nets, repeated
  knots, periodic/clamped parameters, degenerate patches and high degrees.
- New synthetic controls cover eccentric/reversed/multi-section spline lofts,
  rational and inflecting spatial paths, reverse helices, and open spline
  shells/tubes. Loft volume follows the integral of a quadratic homothetic
  section law squared; sweep volume follows section area times independently
  sampled path length. Public local OCP STEP and geometry APIs provide exchange
  controls. No proprietary material, credentials or native requests are used.
  Profiles, pins, inputs and results: `.referee/overnight-perf/`.

## Python bindings · 2026-12-16

- PyO3 public user guide, https://pyo3.rs/v0.30.0/ (accessed 2026-12-16):
  extension module registration and supported Rust/Python versions.
- Maturin public project layout guide, https://www.maturin.rs/project_layout.html
  (accessed 2026-12-16): mixed Rust/Python package configuration.

Python API code was written independently from the requested feature list and
OpenKernel's existing source APIs. No build123d implementation was consulted.
- OCP CAD Viewer public plugin overview,
  https://bernhard-42.github.io/ocp_viewer_docs/plugins/overview/
  (accessed 2026-12-16): explicit conversion to OCCT for viewer compatibility.
  The optional Python bridge uses STEPControl_Reader and was checked locally
  with OCP validity and volume measurements; no viewer implementation copied.

## Soak recovery and showcase kernel fixes · 2026-12-16

Original derivations and synthetic fixtures only: full squared-distance
Newton Hessian, crossed-knot quadrature subdivision, bounded-chart Boolean
tracing, rolling-ball contact fits and sphere pole selection. Inputs are
the frozen local soak and project-authored showcase generator. Local public
OCP APIs provide independent synthetic STEP/analytic controls. No vendor
implementation, proprietary manuals, binaries, credentials or native requests
were consulted. Evidence and rejected experiments remain in .referee/soak-fixes
and .referee/showcase-fixes; see OFFLINE.md for validation scope and limits.

## Public import corpus (2026-12-16)

- NIST MBE PMI test models: https://www.nist.gov/ctl/smart-connected-systems-division/smart-connected-manufacturing-systems-group/mbe-pmi-0 . Official STEP archive from usnistgov/SFA, pinned in `import-corpus/manifest.json`. NIST permits unrestricted use and requests acknowledgement. No endorsement implied.
- ABC: Koch et al., *ABC: A Big CAD Model Dataset For Geometric Deep Learning*, CVPR 2019, https://deep-geometry.github.io/abc-dataset/ . Official STEP example only. Creator copyright and linked public-document terms; cached, not redistributed.
- Fusion 360 Gallery: Lambourne et al., *BRepNet: A Topological Message Passing System for Solid Models*, CVPR 2021. https://github.com/AutodeskAILab/Fusion360GalleryDataset . Five STEP files sampled from s2.0.1 extended STEP archive for non-commercial interoperability research. Dataset license is research-only, distinct from this repository's code license; no downloaded geometry committed.
- u-blox mechanical module models: https://github.com/u-blox/3D-Step-Models-Library . Manufacturer grants use, copying, modification and distribution for any purpose without fee. Three pinned module models substitute for community uploads without clear permissions.
- Local OCCT/OCP STEP reader, ShapeFix, sewing and same-domain unification are used only as a black-box referee. No proprietary kernel libraries, binaries or documentation used. Kernel regressions are independently constructed.

## Curved junction continuity and periodic meshes · 2026-12-16

Original geometric constructions: segment-versus-periodic-polygon seam tests;
monotone cubic parameter changes with unit endpoint speed across intersection
charts; dimensionless NURBS normal tests retaining collapsed poles; exact
linear UV traces of spline isoparametric boundaries and checked UV fits.
Synthetic controls are the project-authored lofted rotor, rotated/scaled
slotted sleeves and rational patches. Local OCP is a black-box STEP referee;
its transfer profile is a timing diagnostic, not an implementation source.
No proprietary kernel material or Onshape requests were used.

## Trimmed sheets and rational surface studies · 2026-12-16

Original implementations and synthetic fixtures: homogeneous Bernstein boundary
constraints and quotient derivatives; exact knot-insertion intervals; shared
cap/wall topology; coincident-support edge splitting. Fender, bottle and
six-sided organic shell control data are authored for this project. No vendor
documentation, binaries, native services or third-party geometry were used.
Local OCCT/OCP STEPControl_Reader, BRepCheck_Analyzer and adaptive BRepGProp
volume integration served only as an independent referee for the six generated
STEP skins/solids. No OCCT modeling output is copied into kernel results.

### Codex Sheets · 2026-12-16 · Miter joins and surface deformations

Original clean-room implementation using existing OpenKernel analytic offset
and support-intersection algorithms for different-support miter caps. Tolerant
partial sewing retains each face's projected curve and explicit uncertainty;
positive rational control hulls bound line/cylinder isocurve reductions.
G2 support extension uses quadratic homogeneous Taylor end spans followed by
exact degree elevation; original control spans remain unchanged. Variable
normal fields and planar-rail draft generators use the existing adaptive fitter.
Original derivative, signed-volume, offset-distance, angle/collapse, periodic
ring and exchange regressions; no vendor binaries, headers or documentation.
Local OCCT referee results are recorded separately after validation.

Local OCCT 7.7.2 independently validated six original generated STEP shapes
(miter solid, tolerant open seam, tolerant sewn solid, rational G2 extension,
variable normal offset and draft). Native XT/STEP readback and area/volume
comparisons also pass. Artifact hashes and measurements are recorded in
.referee/surface-ops/validation.json; no vendor execution or material used.

### Codex Sheets · 2026-12-16 · Miter topology, interference and sheet bridges

Original clean-room implementations: convex planar miter cells from intersected
oriented halfspaces, original-cap tolerance preservation with exact rim UV
curves, a triangle BVH with noncoplanar segment/triangle and coplanar polygon
clipping tests, planar rolling-cylinder contacts, and support-derived Hermite
boundary jets. Curved closed-ring sheet fillets reuse existing OpenKernel
rolling construction without modifying that implementation. No external vendor
material, binaries or services. Global faceted checks explicitly report their
chord approximation and do not claim continuous-surface certification. Local
OCCT checks and original analytic regression evidence are recorded separately.

Local OCCT 7.7.2 validated all six generated joining examples (three solids,
three sheets). Fresh native XT/STEP readback preserves counts and measurements;
original volume controls cover bevel removal, cavity closure and tolerant caps.
Source pin 66e10e8, artifact hashes and measurements are retained under
.referee/sheet-joining/{validation,gate-manifest}.json. OCCT was a read-only
referee; no OCCT-generated modeling output enters the implementation.
## Public import repairs and expanded corpus · 2026-12-16

Fusion 360 Gallery selection now includes the first STEP member of the first
222 sorted design IDs, preserving pilot extras: 224 Gallery files, 256 total.
The pinned archive and research-only terms are unchanged; geometry remains
cached, not redistributed. License: https://github.com/AutodeskAILab/Fusion360GalleryDataset/blob/master/LICENSE.md .

Public STEP schema references (accessed 2026-12-16):
https://steptools.com/docs/stp_aim/html/t_valid_identified_item_in_representation.html
and https://downloads.steptools.com/docs/stp_aim/html/t_item_identified_representation_usage_definition.html
for feature associations versus physical representation membership;
https://steptools.com/docs/stp_aim/html/t_complex_triangulated_face.html
for classifying tessellated-only input without claiming exact B-rep recovery.

Native implementations use original control-hull deviation bounds, knot
insertion, analytic support intersections, vertex-fan connectivity and
orientation-preserving parameter changes. Regression geometry is authored
for this project. Local OCP APIs are used only for external measurement,
pcurve projection and integration-seam controls; no OCCT implementation or
proprietary kernel material was consulted.

## KiCad public STEP import corpus expansion

256 component models from KiCad/kicad-packages3D, commit
`b8b3cfdfad88ba66f21002b3de51dc6f7d55ba5a`, selected round-robin across sorted
library categories and paths before import outcomes, excluding duplicate
content and files over 25 MiB. This covers connectors, semiconductors,
passives, electromechanical parts and mounting hardware.
License: [CC-BY-SA 4.0 with KiCad libraries exception](https://github.com/KiCad/kicad-packages3D/blob/b8b3cfdfad88ba66f21002b3de51dc6f7d55ba5a/LICENSE.md).
Exact file URLs, paths, sizes and hashes are in import-corpus/manifest.json.
Unmodified downloaded models remain in the ignored local cache; no geometry
is redistributed in this repository. No Onshape traffic was used.
### Continuous sheet injectivity bounds · 2026-12-16

Original implementation using B-spline derivative control hulls and rational
quotient bounds with outward-rounded binary64 interval arithmetic. A uniformly
positive symmetric Jacobian of a fixed planar projection proves injectivity
by integrating along straight parameter-domain segments. Unsupported or
inconclusive cases return unresolved. No finite sample or tessellation is
used as proof. Authored scale/pose/rational/span/discontinuity regressions and
crowned fender controls; no proprietary material or Onshape traffic.

Local OCCT7.7.2 validates the original full-size crowned fender STEP sheet.
Native XT/STEP roundtrips retain its continuous injectivity certificate and
measurements. Frozen evidence/hashes: .referee/certified-fender.

### Multi-face bounds and nonconvex prism miters · 2026-12-16

Original continuous pair exclusion uses positive rational control hulls,
outward-rounded projection bounds and exact rectangular shared-carrier UV
seam ownership. No sampled clearance becomes a proof. Original inward prism
construction clips finite wall strips and re-entrant corner wedges against
the original cell using existing native Booleans. Analytic area/volume controls
cover small offsets, neck closure, cavity removal, oblique re-entrant edges,
rotated frames and scales. No external implementation material or Onshape.
Original segmented fender and closed-neck studies use OCCT only as a read-only
STEP referee; measurements and hashes are recorded after validation.

Local OCCT 7.7.2 validated both original panel/neck STEP studies; native XT/STEP
counts and measures agree. Source 009ec07 and artifact hashes are recorded in
.referee/certified-panels. No OCCT modeling output enters kernel construction.

### Chart retention and curved prism topology · 2026-12-16

Original same-carrier endpoint canonicalization resolves redundant coordinate
rounding after unit conversion. Exact UV interval coverage and shared vertex
identities extend seam proofs; planar hulls include geometric resolution budgets.
Native Boolean clipping/unions regularize exact line/circular-arc wall bands
through radius collapse and cavity splitting. Original analytic and topology
regressions, positive/negative contact controls, and rounded wall examples.
No vendor implementation material or Onshape calls. Local OCCT is a read-only
STEP validity and measurement referee, never a source of modeling results.

Frozen combined source750de46: six original STEP studies are OCCT7.7.2-valid;
12 native STEP/XT readbacks agree in counts/measurements. All measured normalized
area/volume differences are below9e-16. Evidence, source pin and artifact hashes
in .referee/curved-proof; no OCCT output is used for kernel construction.

### Tolerant fin intervals and distinct-support contact · 2026-12-16

The tolerant conversion fix derives from the native fin interval contract and
an original failing STEP-to-tolerant-to-XT regression; no format validator was
relaxed. Exact existing surface curves receive bounded per-fin intervals with
original direction, without intermediate duplicate carrier allocation.
Original continuous contact proof uses clamped positive-weight B-spline basis
functions: all controls outside a common boundary row must lie strictly in
opposite coordinate halfspaces. Exact row curves and shared edge ownership
establish permitted contact; no samples or tolerance establish clearance.
Clean-room; no vendor binaries/documents or Onshape calls.

Original finite-support tracer correction rejects false normal-distance roots
outside a NURBS domain and solves termination on the second chart's boundary.
Endpoint acceptance checks both actual supports and forward local reach. The
existing native Boolean engine then rebuilds the changed layer topology.
Original tensor-spline overlap, support-residual, scale/rotation, rational,
volume-conservation and exchange controls; no external modeling implementation.

Exact reversal comparisons additionally require error-free reflected interior
knots; an original0.1-versus0.9 rounding control rejects false exact equality.
Frozen source07c625c:6 original STEP studies are OCCT7.7.2-valid;13 native
readbacks pass. Normalized area/volume differences are below1.3e-12. Provenance,
hashes and logs:.referee/surface-continuation. No OCCT output enters modeling.

### Codex Sheets · radial offset singularities and envelopes

Original derivation from the local first/second surface derivatives: the
normal-map differential is regular before either focal crossing when the
symmetric tangent form G-d II is positive definite. Implemented as a sampled
fitter rejection guard, not a continuous proof. Original analytic radial
sphere/cap layers and positive-radius torus envelopes use existing OpenKernel
surfaces and native subtraction. Independent volume controls integrate the
sphere solid angle and the torus meridian disk clipped to nonnegative radius.
No external implementation or vendor documents consulted; OCCT is only a local
exchange validity/measure referee. No Onshape calls.
The new radial envelope study exposed a STEP domain mismatch despite OCCT
validity passing: a point-only apple-torus bound measured as the full torus.
Original paired pole-to-pole meridian traces now encode the retained domain;
OCCT independently matches analytic area/volume. Closed sheet shell integrals
are recorded separately from material volume, since their solid count is zero.

### Codex Sheets · continuous focal bounds and trimmed arrangements

Original implementation using outward-rounded IEEE binary64 operations on the
stored rational B-spline controls/knots: homogeneous derivative control nets,
interval Cox–de Boor evaluation, quotient-rule jets and positive definiteness
of G-d II over whole parameter rectangles. Continuity and finite subdivision
budgets are explicit prerequisites. No sampled positivity is promoted to proof.
The trimmed sheet adapter reuses OpenKernel's native curve arrangement and UV
loop reconstruction with void-only sheet shell planning; no solid selection or
intersection algorithm is copied or changed. Original analytic, rational,
small-span, scale/pose, trim/hole and exchange regressions. No external vendor
documents, binaries or source consulted; no Onshape calls. OCCT is only the
independent local exchange validity/measure referee.

### Codex Sheets · Adaptive global proof and chart crossings

Original parameter-pair coverage proof: a fixed linear projection with positive
symmetric Jacobian separates all distinct parameters in a convex rectangle;
disjoint interval image bounds separate distant rectangles. Rational derivative
nets and outward-rounded operations are shared with the focal certificate.
Interval knot insertion bounds restricted rational control hulls; projection
of homogeneous nets retains cancellation before interval evaluation. Continuity at knot joins and finite
subdivision budgets are explicit. Samples only choose candidate projections.

Translated spline arrangements use native projected curve/surface roots and
knot insertion, followed by an ordinary UV arrangement and exact SP lifting.
This numerical construction does not claim interval completeness or clearance.
Stored SP parameters preserve branch identity through Green integration and
mesh normal estimation; explicit STEP parameter trims survive coincident ends;
geometric closure of an SP curve is distinguished from smooth periodicity.
All new shapes and regressions are original. No Parasolid binaries/docs,
external implementation, or Onshape calls; local OCCT is an exchange referee.

Periodic SP parameter evaluation follows the same curve-domain wrapping as
the spatial curve; parameter jets are reused for mass, chart outlines and
normal sampling. STEP trim selectors are parsed through the existing bounded
curve validation and emitted inside UV definitions. Final exchange evidence
includes independently integrated imported OCCT surface Jacobians in both UV
directions, preserving raw OCCT quadrature estimates without calibration.

### Import corpus · STEP presentation ownership · 2026-12-16

The public STEP merged-AP EXPRESS definition of
[mechanical_design_geometric_presentation_representation](https://steptools.com/stds/stp_aim/html/t_mechanical_design_geometric_presentation_representation.html)
allows direct mapped views and styled views of shape representations. Used only
for entity ownership semantics: presentation views do not add physical assembly
occurrences, and geometric ownership takes precedence through style wrappers.
Implementation and nested-assembly/independent-part regressions are original.

- STEP occurrence shape ownership (2026-12-16): public EXPRESS definitions of [shape_definition_representation](https://steptools.com/stds/stp_aim/html/t_shape_definition_representation.html), [product_definition_shape](https://steptools.com/stds/stp_aim/html/t_product_definition_shape.html), and [characterized_product_definition](https://steptools.com/stds/stp_aim/html/t_characterized_product_definition.html). A shape can characterize a product relationship as well as a product definition. Used to distinguish redundant occurrence placement representations from occurrence-specific geometry; original generated regressions only.

### Import/healing · AP242 tessellated geometry · 2026-12-18

- Public [ISO 10303-42 tessellation schema](https://www.steptools.com/stds/smrl/data/resource_docs/geometric_and_topological_representation/sys/6_schema.htm) (§6.4.56 and §6.4.61–67) and [CAx-IF Recommended Practices for 3D Tessellated Geometry, v1.1](https://www.mbx-if.org/home/wp-content/uploads/2024/05/rec_prac_3dtess_geo_v11.pdf#page=10) (Figure 3) for point indexing, strip/fan winding, and representation ownership. The Rust reader and synthetic regressions are original. Local OCCT public triangle and geometry APIs supply independent diagnostics only.
- Direct-shell continuation: the faceted-body constructor uses original indexed half-edge pairing, connected vertex-link checks, signed tetrahedral volume for global winding, and existing OpenKernel planar surfaces/body checker. It does not reconstruct missing analytic surfaces or certify arbitrary global self-intersection. FTC08 is assessed separately as a faceted import, never relabeled an exact-source match.

### Fillets · alternating convex/concave corners ("teddy bear") · 2026-12-24

- Blake Courter's public [Teddy Bear Collection](https://grabcad.com/library/teddy-bear-collection) on GrabCAD (4 June 2012): the statement of the test (three square legs 2 long from a shared cube, rounds of radius 1 on the six edges at the middle vertex) and its published picture of how several kernels lay their faces out there. Used only to define the test body and to tell which of the two orders a published picture shows. No model file from the collection was downloaded, opened or measured.
- Blake Courter's public posts of December 2026 ([male and female cases](https://x.com/bcourter/status/2135236668391309791), [the collection and the brep-bench fillet category](https://x.com/bcourter/status/2135400903423185270), [fallback after a failed shell](https://x.com/bcourter/status/2135405507846472071)), for the names "male" (raised middle) and "female" (hollow middle) and the statement of which kernel makes which. They are claims by their author, not measurements: no Parasolid or ShapeKit output was obtained or run.
- [brep-bench](https://github.com/bmander/brep-bench) at upstream 08ffdd14 and the local snapshot of 2026-12-22: the 64 fillet cases, the adapter protocol and its measurer. It has no teddy bear case and records no Parasolid or ShapeKit result.
- The staged construction (first family run through the vertex, creases as halves of the crossing of two equal cylinders, strips swept by a ball two radii from two axes, a sphere touching three cylinders) and its Euler-operator implementation are original. The volume left by three crossing cylinders is the textbook Steinmetz solid. The reference volume in `crates/model/tests/blend_alternating.rs` is an original flux integral, reproduced without the kernel by `demos/fillets/teddy_exact_volume.py`. Local OCCT is a referee for validity, volume and smoothness of exported STEP only.

### Fillets · rounds that swing about a sharp edge · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/l-prism-convex-edges` (local snapshot of 2026-12-22): the statement that the corner a ball makes there is a quarter of a horn torus about the sharp edge's line, and the exact volume and area by Steiner's formula. Used as the definition of the expected solid and as the reference numbers in `crates/model/tests/blend_swing.rs`.
- The construction (straight blends stopped short, the corner joined up by Euler operators, the clearance test) is original. The volume and area of the swing alone in the tests are original integrals of the spandrel about the edge (Pappus's theorem). Local OCCT is a referee for validity, volume, area and smoothness of the exported STEP only.

### Fillets · long arcs, tight corners, room beside a round, every edge of a convex solid · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) fillet cases (local snapshot of 2026-12-22), for the statement of each problem only: `sliver-strip`, `rib-end-rounded-a-hair-under-half-its-width`, `frame-rim-lobe-into-reverse-arc`, `lobed-plate-rims`, `plate-rim-over-a-blended-lug`, `pocket-floor-round-as-tight-as-its-corners`, `l-pocket-floor-round-as-tight-as-its-corners`, `corner-cut-block-every-edge-rounded` and its two neighbours, `tapered-block-every-edge-rounded-past-its-top` and `plate-full-round`. No case's numbers are used by the kernel or its tests; the tests build bodies of their own.
- Rounding every edge of a convex solid as the solid shrunk by the radius and grown again (a morphological opening, the union of the balls that fit inside) is the ordinary rolling-ball meaning of a round and classical convex geometry. Steiner's formula for the volume and area of the parallel body of a convex polytope (V + S r + M r² + 4πr³/3 and S + 2 M r + 4πr², M being half the sum over edges of length times exterior angle) is the test oracle; it is a textbook result written down from memory, no text consulted. The construction of the inward core, the faces that vanish and the flat core of a full round are original.
- The clearance rule for a sewn tool (sides half way to whatever a ray from the points of touch meets, and a refusal if a side shows in the result), arcs told their axis and sense, the ball turning in place at a corner as tight as the round, the per-run ordering of tangent pieces at a vertex and the quarter-turn touch test are original. The exact volumes and areas in `blend_plan.rs` and `blend_tight.rs` are original integrals of the spandrel along the rim (Pappus's theorem, centroid offset r(10 − 3π)/(12 − 3π)).

### Fillets · Parasolid measured through Onshape on the teddy bear · 2026-12-24

- Amy's direction of 24 December 2026 to measure Parasolid through Onshape on the synthetic teddy bear body only (a cube of side 2 with three square bars; no customer or third-party geometry), in a public document, in under fifteen API calls. Eight were made, by another session; the secret was read from the environment and never stored or printed. Public Onshape REST [documentation](https://onshape-public.github.io/docs/) and the [FeatureScript standard library reference](https://cad.onshape.com/FsDoc/library.html), both logged above, give the calls; the fillet feature's parameter names were read from the public mirror of the standard library, [javawizard/onshape-std-library-mirror](https://github.com/javawizard/onshape-std-library-mirror), and used only to drive the referee. Nothing of Onshape or Parasolid is used by the kernel: the result is a STEP export measured by the same Open CASCADE measurer as every other row of `demos/fillets/README.md`.

### Fillets · a ridge nearly flat · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/nearly-flat-ridge` (local snapshot of 2026-12-22), for the statement of the problem only: a ridge half a degree from flat rounded to a radius many times the block's size. The kernel uses none of its numbers; `crates/model/tests/blend_ridge.rs` builds blocks of its own from ten degrees down to a fiftieth of a degree, upright and turned, at three sizes.
- The fault was in the Boolean, not the blend: the point taken to stand for a part of a face was tested against chords of its outline. Testing it against the nearest piece's own curve (the nearest point of a boundary has nothing between it and the point, so the side of that piece is the side of the boundary) is elementary plane geometry and original here. The exact volume and area in the test are the circular segment's, from the section: the corner outside the ball is r²(tan α − α) for a tilt α.

### Fillets · knife edges beside a cylinder · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/half-round-groove-knife-edges` (local snapshot of 2026-12-22): the statement of the problem (a half-round groove as wide as its block, both knife edges rounded) and its exact volume and area, which `crates/model/tests/blend_knife.rs` checks its own formula against at the case's sizes. The formula there is derived afresh for any groove and radius from the section: the trapezium between the edge, the wall's point of touch, the ball's centre and the groove's axis, less a sector of the groove and one of the ball.
- Telling a knife edge from a smooth one by the sense of the normals, choosing the ball's centre on the faces' side, and refusing a ball that rests off the body are original. That touching circles are told by the distance between their centres, and that a difference of two positions is known only to the rounding of the positions, are elementary floating-point analysis written down from first principles; no text consulted.

### Fillets · a round across the mouth of a hole · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/edge-round-across-a-square-hole` (local snapshot of 2026-12-22), for the statement of the problem only: a round whose ball rests on nothing where the edge passes a hole. Commit a2d5464d asked that the ball rest on the body half way along the edge and so refused it; the rule now is that it rest somewhere along the edge. The kernel uses none of the case's numbers. `crates/model/tests/blend_rest.rs` builds blocks of its own, and its exact volume and area are original: the corner outside the ball over the solid lengths, and the hole's wall as it stands under the round, a rectangle, a triangle and a sector of the ball's section.

### Fillets · stops that lean beside a spline wall · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/bezier-dome-one-edge` (local snapshot of 2026-12-22): the statement of the problem (a block under a bicubic Bézier patch, one top edge rounded, the sides at its ends trimming the round) and the volume and area on which two other kernels agree. `crates/model/tests/blend_lean.rs` builds that dome from the statement and holds the kernel to those two numbers; they are the only reference there is for a freeform round, and no kernel code reads them.
- Carrying a spline on beyond its border as the polynomial of its end span is the ordinary meaning of a B-spline's end span (Cox–de Boor); `NurbsCurve::extended` follows the existing `NurbsSurface::extended`. That a ball near a leaning stop rests past the corner, and rolling it on the splines carried on while checking the strip against the faces as held, are original. The flat-top oracle in the tests is original and elementary: a cylinder between two planes cut by two parallel planes is a prism of the corner's section, r²(cot(φ/2) − (π − φ)/2) for an inside angle φ, as long as the edge.

### Intersections · surfaces that touch at a point and cross round it · 2026-12-25

- The two directions in which an intersection curve passes through a point where the surfaces touch are the zeros of the difference of their second fundamental forms. This is in Ye and Maekawa, "Differential geometry of intersection curves of two surfaces", Computer Aided Geometric Design 16, 1999, known by reputation and not opened; the statement follows at once from writing both surfaces as heights over the common tangent plane, and `crates/geom/src/touch.rs` is worked out that way.
- The public XT format reference (already logged), pp. 47-48: a curve's chart holds no singular point, and a limit of type `T` gives the singular point and a point that shows which branch is meant. `xt/src/intersection.rs` writes and reads such ends. Running the reference's rule for chart parameters backwards over one chord, so that the points between keep the parameters the file gives, is elementary.
- Evaluating the interval beside such a point as a cubic only where the cubic is as near both surfaces as rounding allows, taking the vertex that a double root cannot be told from, and giving each fan of a pinched solid its own vertex in STEP are original.
- The checks use the volume a rod and a ring share as an integral of plane lenses between circles, and the volume of a round that ends on a cylinder as an integral of strips. Both are elementary.

### Fillets · a wall with half-round ends on a crown · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/vane-on-a-spherical-crown` (local snapshot of 2026-12-22): the statement of the problem (a disc under a sphere of radius 800 written as one rational biquadratic patch, a thin wall with half-round ends standing on it off centre, the four smooth edges round its foot rounded) and the volume and area it gives for the result. `crates/model/tests/blend_vane.rs` builds the body from the statement and holds the kernel to those two numbers at the case's sizes; no kernel code reads them. The patch is the stereographic chart of a sphere, (2Ru, 2Rv, R(1 − u² − v²)) / (1 + u² + v²), which is classical and written down from memory.
- The fault and its cure are original: sections on parallel planes were chosen for an edge whose direction, at its ends, is square to the line between them, on the sign of a product that is zero but for rounding. Asking that the direction keep a real part along that line is elementary. The bracket the tests put on the other walls and radii is original and elementary too: a section of the fill between two faces at an inside angle φ is r²(cot(φ/2) − (π − φ)/2), and the wall is within seven degrees of square to the crown.

### Fillets · blends with sections that are not circles, and tapering ones · 2026-12-24

- [brep-bench](https://github.com/bmander/brep-bench) cases `fillet/conic-edge`, `fillet/g2-edge`, `fillet/parabolic-cylinder-rim`, `fillet/elliptic-section-cylinder-rim` and `fillet/polynomial-round-with-zero-end-curvature` (local snapshot of 2026-12-22): the statements of the problems, which say what the sections are (a conic by its rho, the crossing of the line from the middle of the chord to the corner; a quarter ellipse; a quartic with its second and fourth control points half way to the corner; a curve of degree seven given by its polynomials), and the volume and area each gives. `crates/model/tests/blend_section.rs` builds those five bodies and holds the kernel to the ten numbers; no kernel code reads them, and the same file's own oracles (the corner between a section and its faces by Gauss's rule, Pappus's theorem round a circular edge) give the same numbers and cover the other angles, distances and sections tried.
- That a conic through two points with given tangents is the rational quadratic Bézier curve on those points and the tangents' crossing, that its middle weight w puts its shoulder w/(1 + w) of the way from the chord to that crossing (so w = rho/(1 − rho)), and that the weight of a circular arc is the cosine of half the angle it turns through, are standard results on conics as rational Bézier curves (Piegl and Tiller, *The NURBS Book*, chapter 7, already logged), written down from memory. The curvature of a Bézier curve at its end, (n − 1)/n times the distance of the third control point from the first leg over the square of that leg, follows from its first two derivatives there, n times the first difference of the control points and n(n − 1) times the second, and is worked out here with no text consulted. Placing the middle control point of a quartic so that each end has its wall's curvature, and making the blend as a chamfer with a curved side, are original.
- [brep-bench](https://github.com/bmander/brep-bench) cases `fillet/variable-radius-edge`, `fillet/variable-radius-concave-edge`, `fillet/variable-radius-obtuse-edge` and `fillet/variable-radius-to-a-point` (same snapshot): the statements (a radius that changes evenly along a straight edge, every section square to the edge an arc of a circle, so that the round is part of a cone that is not round) and their volumes and areas, which `blend_section.rs` checks its own closed forms against before holding the kernel to them. The closed forms are derived in the test file: the face E(s) + r(s)c(t) has the element of area r √(|c′|² + r′²(c × c′)²), which separates when r′ is constant. The cone over a flat base holding a third of the base times the height is classical.
- Drawing a profile toward a point as a solid (`taper` in `crates/model/src/sweep.rs`), with the ruled surface between a rational spline and its smaller copy as the exact cone over it, follows from the control points of a NURBS curve moving with any affine map of the curve (Piegl and Tiller, chapter 3, already logged). Solving for how far a tapering tool runs on past a slanted end is original and elementary.
- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/variable-radius-semicircular-rim` (same snapshot): the statement (a half cylinder's curved rim rounded with a radius that grows with the angle round the axis, every section through the axis a quarter circle) and its volume and area. `blend_section.rs` works the same integrals out by Gauss's rule (each section's area and moment by Pappus's theorem, the face's element of area from its two partial derivatives), checks them against the case's two numbers, and holds the kernel to them for three pairs of radii. Making that face is the existing fit of `crates/model/src/blend/variable/arc.rs` with the ball's circle of contact taken in the plane through the axis; nothing new was consulted.
- The rules for a spline face that touches another face along its own end (`iso_sections`, `Tracer::rimmed` and `touches_at_rims` in `crates/geom/src/intersect.rs`) are original. The observation behind them is elementary: a function with a double zero at the end of its range, perturbed by rounding of either sign, either has no zero near the end or one at the square root of the rounding from it, so the sign of a sample that is zero to rounding says nothing about a crossing. Refusing a section that is flatter than the cylinder it leaves, because it would cross the cylinder, is original too. So is measuring a cell's distance from a spline to the nearest point the spline has before quartering it (`Tracer::apart`), since the distance along the normal is nothing all over the tangent planes of the spline's rim; no source was consulted for it.

### Fillets · a round eased along a run of edges · 2026-12-25

- [brep-bench](https://github.com/bmander/brep-bench) case `fillet/pocket-floor-round-eased-through-tighter-corners` (local snapshot of 2026-12-22): the statement of the problem (a pocket's floor rounded to 6 at the middle of each side, falling evenly to the corners' own 4 where a side meets a corner's quarter circle, every section square to a side a quarter circle, an eighth of a ball at each corner) and its volume and area, which `crates/model/tests/blend_eased.rs` checks against. The case's own closed forms are restated there in general sizes; the integral for what the leaning quarter round shows is the case's.
- `blend_tapered_chain` and the tool it sews (`run_tool` in `crates/model/src/blend.rs`) are original. That the round along a stretch whose radius changes evenly is the cone over one section from the point of the edge's line where the radius would be nought, ruled between the arcs at its ends, is the similarity already used by `taper` and logged above for it. Keeping the tool's far corner as far off each face as the points off them, so that every side is flat, is elementary geometry of two planes. The volume a section turned about an axis holds, by where its middle is (Pappus), is used in a test from general knowledge.
- A spline surface lies in the convex hull of its control points when its weights are positive (Piegl and Tiller, *The NURBS Book*, the convex hull property of chapter 4; recalled from memory, the book not opened). `Hold::Net` in `crates/model/src/boolean/prepare.rs` uses it to see that a spline face and another face share no more than a sheet. The use is original.

### Booleans · nothing past the edge of a spline is a point of it · 2026-12-25

- No source was consulted. That a spline's signed distance is measured past its own edge from the plane it has there is how `NurbsSurface` was already written and noted (`Tracer::apart`, above). Asking that a vertex an edge is said to touch a spline face at, and the end of a curve said to end where two surfaces touch, be within the merging distance of the nearest point the spline has (`past_the_edge` in `crates/model/src/boolean/arrange.rs`) is original and elementary. The volumes `crates/model/tests/spline_edge_touch.rs` holds the cuts to are those already worked out for `blend_section.rs`: a parabola's corner is a third of its triangle, and two hollows of depth d that share a face share d³/15.

### Fillets · a fill and a round at a corner, as Parasolid makes them · 2026-12-27

- Amy's direction of 26 December 2026 to measure Parasolid through Onshape on one corner where a fill and a round meet (about four API calls allowed; one was made, on 26 December, status 200), and of 27 December to replace the kernel's own rule for that corner with Parasolid's. Synthetic bodies only, in a public document: an L (a 40 × 40 × 20 block less a 20 × 20 corner) and a boss (20 × 20 × 10 on the middle of a 40 × 40 × 10 plate), radius 5. Twenty-one bodies were built, measured and deleted in one FeatureScript evaluation, `opFillet` given only its entities and radius, `evVolume` at high accuracy; the secret was read from the environment and never stored or printed. The calls are from the public Onshape REST [documentation](https://onshape-public.github.io/docs/) and the [FeatureScript standard library reference](https://cad.onshape.com/FsDoc/library.html), both logged above. Receipts, the script and the three-kernel comparison are in `~/openkernel-receipts/fillet-demo-20261224/parasolid-corner/`.
- What was taken from it is what the results measure from outside: volume, area and the count and areas of faces. From those, that the odd edge of the three at the corner is blended first and whole, that the other blend goes round the arc it leaves on a torus, and that it carries on past the end of the arc until the wall beside the corner has cut it off, with no flat end. That is used as the definition of the expected solid (`mixed_corners`, `turned_out` in `crates/model/src/blend.rs`), at such a corner only: what Parasolid does with an arc rounded alone where the rim beyond it is left sharp was not measured, and the kernel stops flat there as before. `opFillet`'s documented defaults were in force, tangent propagation off and edge overflow allowed. Nothing of Onshape or Parasolid is in the kernel: the shape is made with the kernel's own rolling-ball tools, a ball turned about the arc's axis.
- The numbers in `crates/model/tests/blend_mixed.rs` are not Parasolid's. They are original: Pappus's theorem for the torus about the arc (spandrel area (1 − π/4) r², centroid offset r(10 − 3π)/(12 − 3π)), and for the run-out a quadrature of the section a turn t past the arc, which reaches R + r(1 − cos t) from the axis, is r(1 − sin t) deep, and is cut by the wall at acos(R / (R + r(1 − cos t))). Parasolid's two solids were then compared with those numbers and agree to nine figures; local OCCT is a referee for validity, volume and area of the exported STEP only.
- The same evaluation showed that Parasolid, like Open CASCADE, joins two like blends that meet round a sharp edge of the other kind in a crease. The kernel is not changed for that here: brep-bench case `fillet/l-prism-convex-edges` (logged above) defines the rolling-ball corner as the expected solid there.
