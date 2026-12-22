set -e
cargo build -p openkernel-bench --example flared_periodic_multiple_sheet_guides --release --locked --offline
target/release/examples/flared_periodic_multiple_sheet_guides /tmp/forge-flared-periodic-multiple-guides-candidate
/usr/bin/python3 -c "import OCP,scipy,hashlib;assert OCP.__version__=='7.7.2.0' and scipy.__version__=='1.13.1' and hashlib.sha256(open(OCP.__file__,'rb').read()).hexdigest()=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355'"
/usr/bin/python3 /tmp/forge-flared-periodic-multiple-guides-candidate-referee.py
