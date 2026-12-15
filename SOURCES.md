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
