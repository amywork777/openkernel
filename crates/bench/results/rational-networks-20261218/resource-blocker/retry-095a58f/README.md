# Second full-validation attempt: disk blocker

Source `095a58fe6aa840e397749054e116ef2ce108241a` (implementation 8a580c0, frozen baseline 1b23ba2 on published 1e6dce4) remains local. All 25 batches were restarted after the first recovery, with both Cargo jobs and Rust test threads capped at four. No test/input/numeric budget changed.

Again only core0 completed. The resource guard terminated its own group during core1 at the 20.25 GiB buffer; live free disk then fell below 20 GiB. This capture observed 20595249152 bytes (19.180820 GiB). No exact aborted-run minimum was persisted or claimed. No full test count, rebuilt candidate wheel, all-referee completion or publication is claimed. Both interrupted runs are excluded from final evidence.

Concurrent external Cargo/rustc activity was observed read-only. No other project process or files were touched, and no exclusive cause of disk fluctuation is asserted. Only the already-recorded owned disposable caches were reclaimed. All source, baseline, focused results, release outputs and receipts remain preserved.

No Sheets build continues. Restore stable disk headroom, verify actual ownership/current main, rebase if moved and rerun every complete full gate, new referee, prior control and rebuilt-wheel pytest before non-force publication. Sheets retains its window; there is no handoff. The validated published milestone remains 1e6dce4.
