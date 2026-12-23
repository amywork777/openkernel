#!/bin/bash
# Native fixtures, then every referee, side by side. No cargo.
set -u
X=target/release/examples; O=/tmp/forge-minimal-section-denominators/candidate; mkdir -p $O/out
$X/minimal_section_denominators $O/out > $O/native.log 2>&1 & a=$!
$X/varying_rational_section_guides $O/varying > $O/varying-native.log 2>&1 & b=$!
$X/legacy_unequal_weight_guides $O/legacy > $O/legacy-native.log 2>&1 & c=$!
$X/diagnose_section_denominator_growth $O/growth > $O/growth-native.log 2>&1 & d=$!
wait $a; echo native $?; wait $b; echo varying-native $?; wait $c; echo legacy-native $?; wait $d; echo growth-native $?
/usr/bin/python3 crates/bench/results/minimal-section-denominator-products-20261223/referee.py $O/out candidate > $O/referee.log 2>&1 & a=$!
/usr/bin/python3 crates/bench/results/varying-rational-section-guides-20261222/forge-varying-rational-sections-referee.py $O/varying candidate > $O/varying-referee.log 2>&1 & b=$!
/usr/bin/python3 crates/bench/results/varying-rational-section-guides-20261222/forge-varying-rational-sections-legacy-audit.py $O/legacy candidate > $O/legacy-audit.log 2>&1 & c=$!
wait $a; echo referee $?; wait $b; echo varying-referee $?; wait $c; echo legacy-audit $?
