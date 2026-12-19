# Generality regression in development

Source 5be61b7 passes the original spent folded-cylinder case under the complete unchanged evaluator: native topology/contact, native STEP/XT round trips and independent OCCT validity, one solid, relative volume error 3.285538858517617e-11. Spent development is 1/7 accepted versus 0/7; not fresh evidence.

The new end-to-end regression preserves that fixture and also checks rigidly transformed/scaled versions. The original succeeds, but the half-scale rotated/translated version fails with TooLarge. Keep this failing regression and investigate before full gates; no acceptance or publication claim. The new36 confirmation is still unopened, and Sheets retains the window. Published main has advanced to919ca75; rebase before further validation.
