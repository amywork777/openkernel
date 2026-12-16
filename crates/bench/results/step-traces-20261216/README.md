# Full-blisk STEP exchange

The synthetic fused 32-blade solid now exports and transfers into OCCT in
4.42 seconds combined (median of five alternating runs, range 4.40–4.70 s).
All five imports contain one valid solid. All five old-format transfers hit
the 30-second timeout; two exploratory transfers exceeded 120 seconds.
Those are censored failures, not measured completion times or a speedup ratio.

Writing alone is 1.82 s (1.82–2.09 s), versus 1.96 s (1.94–1.97 s). These
ranges overlap; the headline improvement is complete exchange. Transfer alone
is 2.61 s (2.58–2.67 s). STEP size falls from 54,628,588 to 39,271,322 bytes.
Concurrent OS work and other sessions' four-job validation remained active;
runs alternate to reduce load and warmup bias. Every output hash is recorded.

The old UV fitter copied every master knot into cubic traces, marked smooth
joins C0 and visited exterior knots of non-clamped curves. The latter caused
some optional traces to be omitted entirely. The writer now fits quintic
Hermite spans inside the valid domain, checks every original knot span at
unchanged model-space tolerance, and preserves C1 joins. Closed winding is
retained. The in-memory body, exact master curves, support surfaces, uncertainty
and model-operation tolerances are unchanged. No geometry was simplified.

Separate profiles identify OCCT's dense 2D trim intersections as the limiter.
Raw profiles, failed cubic/quintic candidates and all output files are retained
under `.referee/export-perf/`. The checked-in generator reproduces the profiled XT byte-for-byte.
The source XT SHA-256 is in `protocol.json`;
it has 104 faces and edges, no explicit vertices, and one material region.
The fixture uses model units numerically equal to millimetres. Ordinary STEP
output labels those numbers as metres; OCCT checks relabel the fixture's unit
to millimetres without changing coordinates. Native checks use unmodified SI
output so the numeric geometry matches the XT source.

Native STEP roundtrip volume and area agree within 1e-12 relative, centroid
within 1e-9 model units. Independent OCCT validity and mass results are recorded
alongside timings; integrated OCCT volume/area errors are7.1e-12/2.6e-11
relative. Four curved-network exchanges also pass native and OCCT checks
(`network-replays.json`). A replay verifier initially asserted identical geometry
storage counts; both baseline and candidate collector imports share 39 support
records instead of 42. The corrected verifier compares topology and mass,
allowing identical support reuse. The failed assertion is preserved in the
local `replays/verification-correction.json` receipt.

Reproduce the source fixture and writer with the checked-in driver:

```sh
python3 import-corpus/cargo_locked.py build --release --locked -p openkernel-bench --example blisk_exchange
target/release/examples/blisk_exchange generate /tmp/blisk.xt
target/release/examples/blisk_exchange export /tmp/blisk.xt /tmp/blisk.step
target/release/examples/blisk_exchange verify /tmp/blisk.xt /tmp/blisk.step
```

Use the chosen `CARGO_TARGET_DIR` instead of `target` when set. Generation and
XT loading are outside the reported writer timer. Verification includes full
mass integration and is deliberately outside the performance measurements.
The fixture is synthetic clean-room geometry; there were no Onshape calls.
