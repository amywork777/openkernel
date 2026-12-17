# Normal offsets of complete fitted torus sheets

The published baseline rejects all 24 frozen normal-offset cases. The spline fitter succeeds, but reconstruction rejects the legitimate empty boundary of a complete periodic face. The fix retains that closed face.

Thickening also needs two connected boundary shells and a distinct enclosed void region. A single shell containing two disconnected toroidal caps fails topology checks. Connecting both caps to the exterior misrepresents the cavity and fails independent STEP export. The layer builder now records the actual nesting without changing the exporter.

The cases cover two scales, both source orientations, three nonconstant scalar fields, and both signs of a small subsequent normal offset. Source and offset sheets round-trip through XT and STEP. Layers export both formats and are independently read through STEP.

The OCP referee validates offset sheets and single-solid layers. It checks 323 independently calculated normal-displacement points for each offset. Separate quadrature of the source's first and second derivatives integrates area, mean curvature and Gaussian curvature on each actual spline span. Quadrature orders six and eight must agree after dimensional normalization. The total Gaussian curvature must agree with the torus topology. The resulting parallel-surface area and layer-volume formulas are compared against both native mass properties and independent OCP mass properties.

Fixed budgets remain position 1e-6 and relative area/volume 1e-7. Sampled focal-crossing rejection remains enabled. These checks are not a continuous regularity or global self-intersection certificate. No complete-sphere pole or arbitrary-support parity claim is made.
