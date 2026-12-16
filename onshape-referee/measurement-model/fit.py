import json,hashlib,sys
from pathlib import Path
import numpy as np
sys.path.insert(0,'onshape-referee');import noise
rows=json.loads(Path('onshape-referee/measurement-model/features-01.json').read_text());baseline=np.array([r['baseline'][2:] for r in rows]);native=np.array([r['native'][2:] for r in rows]);fold=np.array([int(hashlib.sha256(r['identity'][4].encode()).hexdigest(),16)%5 for r in rows]);f=np.array([r['features'][1:6] for r in rows]);mesh=np.array([r['features'][6] for r in rows]);gate=np.array([r['features'][0][-1]==0 for r in rows])
# Generic surface contributions or mesh integration bias; no family/seed features.
features={'mesh':([mesh[:,0:1]],[mesh[:,1:2]],[mesh[:,2:5]]),'surface':([f[:,:,0]],[f[:,:,1]],[f[:,:,2:5]]),'both':([f[:,:,0],mesh[:,0:1]],[f[:,:,1],mesh[:,1:2]],[f[:,:,2:5],mesh[:,None,2:5]])}
def scores(readings):
 return {key:sum(all(noise.checks(r['native'],r['baseline'][:2]+list(x),t)) for r,x in zip(rows,readings)) for key,t in [('strict',noise.Thresholds()),('calibrated',noise.frozen()[0])]}
print('base',scores(baseline));out={}
for name,(vx,ax,cx) in features.items():
 xv=np.concatenate(vx,axis=1)*gate[:,None];xa=np.concatenate(ax,axis=1)*gate[:,None]
 xc=mesh[:,None,2:5] if name=='mesh' else np.concatenate(cx,axis=1)
 xc=xc*gate[:,None,None]
 truth=[(native[:,0]/baseline[:,0]-1),(native[:,1]/baseline[:,1]-1),(native[:,2:]-baseline[:,2:]).reshape(-1)]
 coeff=[];pred=baseline.copy();cv=baseline.copy()
 for k,x in enumerate([xv,xa,xc.transpose(0,2,1).reshape(-1,xc.shape[1])]):
  # Standardized ridge fixed at 1% to avoid fitting ill-conditioned direction features.
  def fit(sel):
   a=x[sel];y=truth[k][sel];scale=np.sqrt(np.mean(a*a,axis=0));scale=np.maximum(scale,1e-20);z=a/scale
   return np.linalg.solve(z.T@z+np.eye(z.shape[1])*len(z)*.01,z.T@y)/scale
  c=fit(np.ones(len(x),bool));coeff.append(c.tolist());change=x@c
  if k<2:pred[:,k]*=1+change
  else:pred[:,2:]+=change.reshape(-1,3)
  for j in range(5):
   mask=fold==j;train=~mask
   if k==2:mask=np.repeat(mask,3);train=np.repeat(train,3)
   change=x[mask]@fit(train)
   if k<2:cv[fold==j,k]*=1+change
   else:cv[fold==j,2:]+=change.reshape(-1,3)
 out[name]=dict(coefficients=coeff,fitted=scores(pred),grouped_cv=scores(cv),predicted=pred.tolist(),cv=cv.tolist())
 print(name,out[name]['fitted'],out[name]['grouped_cv'],coeff)
Path('.referee/measurement-model/fits-01.json').write_text(json.dumps(out,indent=2))
