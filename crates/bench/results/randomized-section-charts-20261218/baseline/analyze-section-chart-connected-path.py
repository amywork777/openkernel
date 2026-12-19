exec(compile(Path('/tmp/analyze-section-chart-cylinder-roots.py').read_text().replace('out.mkdir()', 'assert out.is_dir()').replace("print(json.dumps(summary,indent=2))", "None"),'/tmp/analyze-section-chart-cylinder-roots.py','exec'))
u=dot(a['x_axis'],normal);v=dot(cross(a['axis'],a['x_axis']),normal);phase=math.atan2(v,u)
limit=math.acos((-b['radius']-separation)/a['radius']);assert separation+a['radius']<b['radius'] and abs(separation-a['radius'])>b['radius']
lambdas=[]
for row in rows:
 theta=(row['theta']-phase+math.pi)%(2*math.pi)-math.pi
 first=math.acos(theta/limit);lambdas.append(first if row['branch']==1 else 2*math.pi-first)
def point(lam):
 theta=phase+limit*math.cos(lam);radial=add(mul(a['x_axis'],a['radius']*math.cos(theta)),mul(cross(a['axis'],a['x_axis']),a['radius']*math.sin(theta)));base=add(a['point'],radial);q=sub(base,b['point']);ap=sub(a['axis'],mul(b['axis'],dot(a['axis'],b['axis'])));qp=sub(q,mul(b['axis'],dot(q,b['axis'])));beta=dot(ap,qp);gamma=dot(qp,qp)-b['radius']**2;disc=max(0.,beta*beta-alpha*gamma);axial=(-beta+math.copysign(math.sqrt(disc),math.sin(lam)))/alpha;return add(base,mul(a['axis'],axial))
assert all(norm(sub(point(lam),end))<1e-12 for lam,end in zip(lambdas,ends))
positive=(lambdas[1]-lambdas[0])%(2*math.pi);paths=[]
for delta in [positive,positive-2*math.pi]:
 lengths=[]
 for n in [1024,4096,16384]:
  ps=[point(lambdas[0]+delta*i/n) for i in range(n+1)];lengths.append({'segments':n,'length':sum(norm(sub(y,x)) for x,y in zip(ps,ps[1:]))})
 paths.append({'lambda_delta':delta,'lengths':lengths})
result={'phase':phase,'angular_limit':limit,'endpoint_lambda':lambdas,'paths':paths,'existing_extent':13.33202765725491,'interpretation':'The double axial roots at the two discriminant zeros connect both signs into one closed intersection loop. Both routes and converged polygonal length estimates are recorded; this is independent development geometry, not a score.'}
(out/'connected-path.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))
