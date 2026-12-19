from pathlib import Path
from decimal import Decimal, localcontext
import json,math
root=Path('/tmp/openkernel-fillet-section-charts/.referee/section-charts-monotonic-independent');root.mkdir()
rows=[]
for a in [2.**-20,1.,1024.]:
 b=a
 for _ in range(6):b=math.nextafter(b,math.inf)
 h=b-a;m=n=1.05*h;raw=[a,a+m/5,a+2*m/5,b-2*n/5,b-n/5,b];local=[0.,m/5,2*m/5,h-2*n/5,h-n/5,h]
 with localcontext() as c:
  c.prec=80;A,B,M,N=map(Decimal.from_float,[a,b,m,n]);v=[A,A+M/5,A+2*M/5,B-2*N/5,B-N/5,B];steps=[v[i+1]-v[i] for i in range(5)];assert min(steps)>0
 assert min(local[i+1]-local[i] for i in range(5))>0
 assert not all(raw[i+1]>raw[i] for i in range(5))
 rows.append(dict(a=a,b=b,h=h,slopes=[m,n],absolute_controls=raw,local_controls=local,exact_minimum_step=str(min(steps))))
(root/'result.json').write_text(json.dumps(dict(scope='Independent 80-digit evaluation of the identical real quintic monotonicity criterion; no geometry or tolerance changes',rows=rows),indent=2)+'\n')
(root/'run.py').write_bytes(Path(__file__).read_bytes());print('Three parameter origins: exact derivative controls positive; absolute arithmetic collapses, local arithmetic preserves them')
