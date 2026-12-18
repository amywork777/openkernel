"""Separate stored-pole loss from double-precision evaluator cancellation."""
import json,argparse
from pathlib import Path
from functools import lru_cache
from decimal import Decimal,getcontext
getcontext().prec=80
class Arithmetic:
 mpf=Decimal
 @staticmethod
 def sqrt(x):return x.sqrt()
mp=Arithmetic()
p=argparse.ArgumentParser();p.add_argument('--output',default='.referee/knot-conditioning');a=p.parse_args();out=Path(a.output)

def jet(c,u):
 k=list(map(mp.mpf,c['knots']));p=c['degree'];u=mp.mpf(u);w=list(map(mp.mpf,c['weights']));points=[[mp.mpf(x) for x in q] for q in c['points']]
 @lru_cache(None)
 def b(i,d,order):
  if order>d:return mp.mpf(0)
  if d==0:return mp.mpf(int(k[i]<=u<k[i+1]))
  left=k[i+d]-k[i];right=k[i+d+1]-k[i+1]
  if order:return (d*b(i,d-1,order-1)/left if left else 0)-(d*b(i+1,d-1,order-1)/right if right else 0)
  return ((u-k[i])*b(i,d-1,0)/left if left else 0)+((k[i+d+1]-u)*b(i+1,d-1,0)/right if right else 0)
 h=[[sum(w[i]*(points[i][j] if j<3 else 1)*b(i,p,d) for i in range(len(w))) for j in range(4)] for d in range(3)]
 q=[h[0][j]/h[0][3] for j in range(3)];du=[(h[1][j]-q[j]*h[1][3])/h[0][3] for j in range(3)];dd=[(h[2][j]-2*du[j]*h[1][3]-q[j]*h[2][3])/h[0][3] for j in range(3)];return [q,du,dd]
def norm(v):return mp.sqrt(sum(x*x for x in v))
rows=[]
for case in json.loads((out/'native.json').read_text()):
 original=case['stages'][0]['curve'];stages=[]
 for stage in case['stages'][1:]:
  observations=[o for o in stage['observations'] if .18999999999999<o['u']<.19000000000001]
  record=dict(stage=stage['stage'],max_stored_d2_error=0.,max_native_evaluation_d2_error=0.)
  for observation in observations:
   u=observation['u'];expected=jet(original,u);actual=jet(stage['curve'],u)
   stored=float(norm([x-y for x,y in zip(actual[2],expected[2])]))
   evalerror=float(norm([mp.mpf(x)-y for x,y in zip(observation['jet'][2],actual[2])]))
   if stored>record['max_stored_d2_error']:record.update(max_stored_d2_error=stored,worst_u=u,stored_d2=list(map(float,actual[2])),reference_d2=list(map(float,expected[2])))
   record['max_native_evaluation_d2_error']=max(record['max_native_evaluation_d2_error'],evalerror)
  stages.append(record)
 rows.append(dict(key=case['key'],stages=stages))
result=dict(precision_decimal_digits=80,input_values='exact stored f64 values converted to Decimal',cases=rows)
(out/'high-precision.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))
