import json,subprocess,sys
V='crates/bench/results/closed-path-sheet-sweeps-supplement-v2-20261223';F='crates/bench/results/closed-path-sheet-sweeps-20261223';label=sys.argv[1];B=f'/tmp/forge-closed-path-supplement-v2/{label}';E='target/release/examples/closed_path_sheet_'
ex=[a for n in('sweeps','sweeps_v2','supplement','offgrid') for a in('--example','closed_path_sheet_'+n)];py=lambda f,*a:['/usr/bin/python3','-B','-W','error',f'{V}/{f}',*a]
jobs=[[['cargo','build','--release','-p','openkernel-bench',*ex],[0],1500],[[E+'offgrid',B+'/offgrid'],[0],600],[[E+'supplement',B+'/supplement'],[0],600],[[E+'sweeps',B+'/frozen'],[0],600],[[E+'sweeps_v2',B+'/corrected'],[0],600],
 [py('rounded_v2.py',B+'/supplement',B+'/rounded','candidate'),[0,1],600],[py('candidate_offgrid.py',B+'/offgrid',B+'/frozen',B+'/smooth','candidate'),[0,1],600],[['/usr/bin/python3','-B',F+'/referee.py',B+'/frozen','candidate'],[0,1],900],[['/usr/bin/python3','-B',F+'/referee.py',B+'/corrected','candidate'],[0,1],900],[py('nonplanar_v2.py',B+'/nonplanar'),[0,1],600],
 [['/usr/bin/python3','-B',F+'/selftest.py',B+'/selftest',B+'/frozen'],[0,1],600]]
subprocess.run([sys.executable,'-B',V+'/run.py',label,json.dumps(jobs)],check=True)
