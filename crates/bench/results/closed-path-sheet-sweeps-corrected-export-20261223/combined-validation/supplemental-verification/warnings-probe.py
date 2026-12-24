"""Read-only: do the matmul warnings appear on ordinary finite input, and does the product equal one computed without BLAS?"""
import warnings,platform,sys,numpy as np
warnings.simplefilter('always');rng=np.random.default_rng(7);seen={};worst=0.;finite=True
for n in (4225,8450,16900,33800,67600):
 for name,M in(('identity',np.eye(3)),('rotation',np.linalg.qr(rng.normal(size=(3,3)))[0])):
  for k in range(20):
   a=rng.uniform(-20,20,(n,3))
   with warnings.catch_warnings(record=True) as w:
    warnings.simplefilter('always');q=a@M
   r=np.stack([a[:,0]*M[0,j]+a[:,1]*M[1,j]+a[:,2]*M[2,j] for j in range(3)],1)
   finite&=bool(np.isfinite(a).all() and np.isfinite(q).all());worst=max(worst,float(abs(q-r).max()))
   for x in w:seen[(name,str(x.message))]=seen.get((name,str(x.message)),0)+1
print('python',platform.python_version(),'numpy',np.__version__,'all finite',finite,'largest difference from plain sums',worst);print(seen)
