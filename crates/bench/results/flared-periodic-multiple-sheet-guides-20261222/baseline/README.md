Frozen baseline only

Published source 56bd3be rejects all 24 flared or tapered periodic lofts with multiple polynomial guides. All 24 one-guide controls pass sampled geometry, periodic topology and native STEP/XT round trips. All 48 AP214/AP242 controls pass the original OCCT 7.7.2.0 referee using unchanged 1e-12 integration precision, 1e-7 relative area and 1e-6 position budgets. All preflight and artifact hashes were reverified before this freeze. No production source changed. No publication permission.

The first freeze attempt stopped before creating this directory because its assertion guessed the display prefix as "unsupported modelling operation". The actual recorded prefix is "not handled yet". The exact actual error is now checked, with no geometry or referee change.
