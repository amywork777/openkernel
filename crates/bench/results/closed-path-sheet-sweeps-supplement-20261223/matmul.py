"""Diagnosis of the matmul warnings the frozen gate prints. Finite inputs whose exact product is known."""
import warnings
import numpy as np
print('numpy',np.__version__,'BLAS',np.show_config('dicts')['Build Dependencies']['blas'].get('name'))
warned=False
for name,x in(('ones',np.ones((38025,3))),('ring-sized values',np.random.default_rng(1).uniform(-7,7,(38025,3))),('eight rows of ones',np.ones((8,3)))):
 with warnings.catch_warnings(record=True) as w:
  warnings.simplefilter('always');y=x@np.eye(3)
 with np.errstate(all='raise'):z=np.einsum('ij,jk->ik',x,np.eye(3))
 assert np.isfinite(x).all() and np.array_equal(y,x) and np.array_equal(z,x);warned|=bool(w)
 print(name,'| product exact: yes | einsum with every fault raised: exact | matmul said:',sorted({str(i.message) for i in w}) or 'nothing')
print('RESULT','status flags raised inside the BLAS kernel, not by the data' if warned else 'no warning on this host')
