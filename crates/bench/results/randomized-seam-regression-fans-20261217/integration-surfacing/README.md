# Combined revolution/fillet supplemental validation

Canonical fillet source 5b23730 and isolated validation source dbf46ba have
identical Git tree df02e8c993ef4ea4ec10769cd79906a992653559, both on ad10e6a.
The canonical run supplies full Rust gates; duplicate queued gates were
cancelled before starting. Supplemental source stayed frozen and clean.

Strict Python Clippy (default/all-feature), a newly built release wheel,
315 Python tests (2 skipped), the closed-meridian revolution referee and
every prior surfacing control command from the published revolution receipt
pass. Exact commands, timings, source guards, wheel/native-module hashes and
reports are archived here. The wheel was installed into an isolated target
directory; the Sheets Python environment was not modified. Geometry budgets,
reference constructions and reported historical reference limitations are
unchanged; no reference-kernel parity claim is made.

The first supplemental attempt stopped before Python tests because its path
check compared resolved /private/tmp against literal /tmp. The failed attempt
is preserved. Canonical paths and exact wheel-extension hash verified that
the intended newly built module had been loaded. Only the path check was
corrected; passed lint/build/install stages were retained and all Python tests
and surfacing measurements then ran once. No measurement failure was hidden.

Shared Cargo lock, maximum four build jobs and strict >20 GiB free space were
maintained. The lock was released between commands. Only unused owned Kernel
debug cache was reclaimed; raw frozen binaries and exchange artifacts remain
locally cached. No Onshape or proprietary kernel was called.
