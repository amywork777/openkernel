# Loads only the closed-form functions from the referee; times references and cross-checks derivatives.
import re,time,math,sys
from concurrent.futures import ProcessPoolExecutor
from scipy.integrate import quad
src=open('/tmp/forge-varying-rational-sections-referee.py').read()
exec(src[src.index('STATIONS='):src.index('def all_entities')])
def one(a):
 t=time.time();m,w,tol=a;return area(m,w,tol),time.time()-t
if __name__=='__main__':
 P=[1.,.8,1.2,1.];h=1e-6;worst=0
 for m in (VARYING,SHARED):
  for u in (.1,.37,.8):
   for v in (.2,.5,.9):
    _,su,sv=surface(u,v,m,P)
    fu=[(a-b)/(2*h) for a,b in zip(surface(u+h,v,m,P)[0],surface(u-h,v,m,P)[0])]
    fv=[(a-b)/(2*h) for a,b in zip(surface(u,v+h,m,P)[0],surface(u,v-h,m,P)[0])]
    worst=max(worst,*[abs(a-b) for a,b in zip(su+sv,fu+fv)])
 print('derivative check',worst)
 jobs=[(m,w,t) for m in (SHARED,VARYING) for w in ([1.]*4,P) for t in (1e-10,1e-12)]
 with ProcessPoolExecutor(4) as ex:
  for j,r in zip(jobs,ex.map(one,jobs)):print(j[0][0],j[1][1],j[2],repr(r[0]),round(r[1],1),'s')
