from pathlib import Path
import ast
names=['gates','reclaim-tests','freeze','controls','evaluate','prior','fresh','summarize','surfacing','sweeps-supplement','remaining']
for name in names:
 s=Path('/tmp/forge-post-search-'+name+'.py').read_text()
 for a,b in [('/tmp/openkernel-fillet-post-search','/tmp/openkernel-fillet-section-charts'),('/tmp/forge-post-search-','/tmp/forge-section-charts-'),('.referee/post-search-validation','.referee/section-charts-validation'),('/tmp/openkernel-post-search-baseline-','/tmp/openkernel-section-charts-baseline-'),('/tmp/openkernel-post-search-general-baseline-','/tmp/openkernel-section-charts-general-baseline-'),('ok-post-search-','ok-section-charts-'),('randomized-post-search-fans-20261218','randomized-section-charts-20261218'),('evaluated_cases=516','evaluated_cases=552'),("['evaluated_cases']==516","['evaluated_cases']==552")]:s=s.replace(a,b)
 if name in ['prior','summarize']:
  s=s.replace("[('previous-search-mixed',24)","[('previous-post-search-mixed',24),('previous-post-search-convex',12),('previous-search-mixed',24)")
 if name=='evaluate':
  s=s.replace("['previous-search-mixed','previous-search-convex'","['previous-post-search-mixed','previous-post-search-convex','previous-search-mixed','previous-search-convex'")
  s=s.replace("elif phase.startswith('previous-search-'):","elif phase.startswith('previous-post-search-'):\n receipt=root/'crates/bench/results/randomized-section-charts-20261218/prior-plans/randomized-post-search-fans-20261218';cases=json.loads((receipt/'plan.json').read_text())[phase.rsplit('-',1)[1]]\nelif phase.startswith('previous-search-'):",1)
 if name=='surfacing':
  s=s.replace("folder=root/'crates/bench/results/rational-guide-shapes-20261218'","folder=root/'crates/bench/results/rational-networks-20261218'").replace('assert len(batches)==18','assert len(batches)==20')
 if 'RUST_TEST_THREADS' not in s:s=s.replace("CARGO_INCREMENTAL='0'","CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4'")
 ast.parse(s);Path('/tmp/forge-section-charts-'+name+'.py').write_text(s)
print('Prepared 11 isolated validation scripts; not pinned or run')
