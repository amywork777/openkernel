# Variable displacement on finite periodic-support windows

Validated combined source `280841af4265116fea3e69c0cee7346d95a75ca3` after rebasing onto published cylindrical-stop milestone `502ba73`.

The previous variable-offset fit copied periodicity from the entire analytic support. This incorrectly forced open partial cylinder, cone and torus windows to close and rejected otherwise valid displacements. A fit direction is now periodic only when the scalar field's finite window spans one support period within floating-point roundoff. Complete-period seam constraints remain enforced; incompatible scalar values still reject rather than silently opening the seam. Existing NURBS same-domain requirements are unchanged.

Three Rust regressions cover partial cylinder/cone/torus windows, constant and bilinear fields, both face senses, shifted complete angular windows, incompatible full-period fields, and torus windows complete in only one of the two directions. Each accepted case samples the original UV-corresponding target and checks face orientation and native topology. Six Python parameter cases import STEP sources, apply both field types, and round-trip offsets through STEP and XT.

Independent OCCT readback accepts all20 STEP offsets as valid single-face sheets with preserved orientation. For each case,323 sampled oriented normal-displacement targets lie on the offset support within1e-6 model units. These checks sample the support, not a continuous global error or injectivity certificate. Full-period cylinder/cone cases and both singly periodic torus directions are included.

Combined gates pass fmt, both strict workspace Clippy modes, Python Clippy, 1115 all-feature release Rust tests including doctests, and75 Python tests with2 optional skips. Previous oriented offset/layer controls12/12 and conical controls12/12 were regenerated and independently checked unchanged. Cone relative volume agreement remains below the original1e-7 budget after exact rational rim export.

Reproduce with the rebuilt Python3.12 wheel using `generate.py`, then local system Python with OCCT using `referee.py`. Reports, combined gate log, source and wheel hash accompany this receipt. OCCT is a referee only. No performance, general self-intersection or arbitrary scalar-field success claim is made.
