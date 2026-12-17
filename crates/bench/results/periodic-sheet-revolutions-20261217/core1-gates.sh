#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo test -p openkernel-model --all-features --release --locked --test along --test analytic_mixed_fans --test attributes --test blend --test blend_chain --test blend_corner --test blend_cylinder --test blend_mixed --test blend_variable --test blend_vertex --test boolean --test boolean_identities --test boolean_many --test chamfer --test checker --test clamped_seam_guides --test close_contacts --test compare --test compat --test curved_junction --test curved_network --test curved_pole --test draft --test euler --test facet --test general_corners --test general_volume --test healing --test healing_curve_charts --test healing_edge_fans --test healing_shells --test healing_slivers --test healing_vertices --test imprint --test loft --test mass --test mass_nearby_branches --test measurement_model --test mixed_four_way --test noncircular_mixed_fans --test offset --test organic_blend --test pattern --test periodic_trims --test polar_mesh --test poles --test primitives --test projected_mass --test query --test ref_mining --test rejoin'
echo PERIODIC_REVOLUTIONS_CORE1_PASS

test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"
