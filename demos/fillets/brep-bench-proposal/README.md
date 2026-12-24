# A teddy bear for brep-bench

Two cases written in brep-bench's case format, offered for its fillet
category, which has no alternating convex and concave corner yet. They are
not part of brep-bench and have not been reviewed by its maintainers.

The volumes and the area come from `../teddy_exact_volume.py`, which uses
neither kernel. Two terms are smooth double integrals done by quadrature,
good to about eleven figures; the cases' tolerance is one part in a
million. OpenKernel's solids agree with them to 5e-13 (volume) and 4e-13
(area).

Whether a kernel that makes the other order than the one a case asks for
should count as wrong or as a different, stated convention is for the
bench's maintainers to say.
