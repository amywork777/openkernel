from pathlib import Path
import ast,json,re,math
root=Path('/tmp/openkernel-fillet-section-charts');out=root/'.referee/section-charts-cylinder-analysis';out.mkdir()
text=(root/'.referee/section-charts-baseline-diagnostic01/projection-fresh-mixed/post-search-confirmation-03.stderr.log').read_text();domain=next(l for l in text.splitlines() if 'CHART DOMAIN' in l);supports=[l for l in text.splitlines() if 'CHART SUPPORT' in l][:2]
vec=lambda s:tuple(map(float,re.search(r'x: ([^,]+), y: ([^,]+), z: ([^ }]+)',s).groups()))
add=lambda a,b:tuple(x+y for x,y in zip(a,b));sub=lambda a,b:tuple(x-y for x,y in zip(a,b));mul=lambda a,t:tuple(x*t for x in a);dot=lambda a,b:sum(x*y for x,y in zip(a,b));cross=lambda a,b:(a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]);norm=lambda a:math.sqrt(dot(a,a))
radius=float(re.search(r' radius ([\deE.+-]+)',domain)[1]);ends=[vec(s) for s in re.findall(r'Vec3 \{[^}]+\}',domain)]
cs=[]
for s in supports:
 vs=re.findall(r'Vec3 \{[^}]+\}',s);cs.append({'point':vec(vs[0]),'axis':vec(vs[1]),'radius':float(re.search(r'radius: ([^,]+)',s)[1])-radius,'x_axis':vec(vs[2])})
a,b=cs;k=cross(a['axis'],b['axis']);alpha=dot(k,k);normal=mul(k,1/math.sqrt(alpha));separation=dot(sub(a['point'],b['point']),normal)
# For each angular point on cylinder A, the axial-coordinate quadratic
# on cylinder B has D = alpha*(rb^2 - (separation + ra*cos(theta-phi))^2).
margin=b['radius']-(abs(separation)+a['radius']);min_discriminant=alpha*(b['radius']**2-(abs(separation)+a['radius'])**2)
rows=[]
for p in ends:
 q=sub(p,a['point']);axial=dot(q,a['axis']);radial=sub(q,mul(a['axis'],axial));theta=math.atan2(dot(radial,cross(a['axis'],a['x_axis'])),dot(radial,a['x_axis']));base=sub(p,mul(a['axis'],axial));other=sub(base,b['point']);ap=sub(a['axis'],mul(b['axis'],dot(a['axis'],b['axis'])));qp=sub(other,mul(b['axis'],dot(other,b['axis'])));beta=dot(ap,qp);gamma=dot(qp,qp)-b['radius']**2;disc=beta*beta-alpha*gamma;roots=[(-beta-math.sqrt(disc))/alpha,(-beta+math.sqrt(disc))/alpha];rows.append({'point':p,'theta':theta,'axial':axial,'roots':roots,'branch':min(range(2),key=lambda i:abs(roots[i]-axial)),'nearest_axial_error':min(abs(t-axial) for t in roots)})
summary={'source':'Published1e6dce4 diagnostic, spent development case03 only','supports':cs,'blend_radius':radius,'separation':separation,'axis_cross_squared':alpha,'radial_clearance_margin':margin,'global_min_discriminant':min_discriminant,'endpoints':rows,'interpretation':'If margin>0, discriminant is strictly positive at every angular station: the two real axial roots never meet and define disjoint loops. Endpoints on different root signs cannot be joined by chart subdivision.'}
(out/'analysis.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps(summary,indent=2))
