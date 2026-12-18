import bisect,json,math
from pathlib import Path
nodes=[(.1834346424956498,.362683783378362),(.525532409916329,.3137066458778873),(.7966664774136267,.2223810344533745),(.9602898564975363,.1012285362903763)]
rows=[]
for radius in [.1,1.,10.]:
 angles=[2*math.pi*(i/24+.04*math.sin(2*math.pi*i/24)) for i in range(19)]
 chart=[0.];scale=1.
 for i,(a,b) in enumerate(zip(angles,angles[1:])):
  if i:scale*=math.cos((angles[i]-angles[i-1])/2)/math.cos((b-a)/2)
  chart.append(chart[-1]+2*radius*math.sin((b-a)/2)*scale)
 def angle(t):
  i=min(len(chart)-2,max(0,bisect.bisect_right(chart,t)-1));d=chart[i+1]-chart[i];a=(t-chart[i])*math.sin(angles[i+1]-angles[i])/d;return angles[i]+math.asin(a)
 def speed(t):
  i=min(len(chart)-2,max(0,bisect.bisect_right(chart,t)-1));d=chart[i+1]-chart[i];s=math.sin(angles[i+1]-angles[i])/d;return radius*s/math.sqrt(1-((t-chart[i])*s)**2)
 def integral(a,b):
  half=(b-a)/16;return half*sum(w*(speed(a+(2*i+1)*half-half*x)+speed(a+(2*i+1)*half+half*x)) for i in range(8) for x,w in nodes)
 start=chart[4]+.02*(chart[5]-chart[4]);end=chart[8]-.02*(chart[8]-chart[7]);total=radius*(angle(end)-angle(start))
 for side in [0,1]:
  a=start if side==0 else end
  for fraction in [.02,.08,.16,.24]:
   b=a+(end-start)*fraction*(-1 if side==0 else 1);cuts=[min(a,b)]+[t for t in chart if min(a,b)<t<max(a,b)]+[max(a,b)];exact=radius*(angle(b)-angle(a));split=sum(integral(x,y) for x,y in zip(cuts,cuts[1:]))*(1 if b>a else -1);old=integral(a,b)
   row=dict(radius=radius,side=side,fraction=fraction,old_distance_error=abs(old-exact),split_distance_error=abs(split-exact),radius_error=abs(old-exact)*.05*radius/total);rows.append(row);assert abs(split-exact)<1e-12*radius
out=Path('/tmp/openkernel-fillet-too-large-class/.referee/too-large-analytic-distance.json');out.write_text(json.dumps(dict(reference='Exact circular arc length, independent analytic parameterization; same eight-point/eight-panel quadrature and unchanged precision, splitting only at native joins.',rows=rows),indent=2)+'\n');print('ANALYTIC CASES',len(rows),'old worst distance',max(r['old_distance_error'] for r in rows),'new worst',max(r['split_distance_error'] for r in rows),'old radius worst',max(r['radius_error'] for r in rows))
