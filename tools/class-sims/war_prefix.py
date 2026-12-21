"""war_prefix.py SPEC LEVEL ORDER [RUNS]: shares of each prefix of a fixed ability order (and swings alone) against the target curve, with ./war_pr.
ORDER is comma-separated ability ids. Params from $WARP (default war_final.json), overridden by $WARX (a JSON object)."""
import json,subprocess,sys,os
spec,level,order=sys.argv[1],int(sys.argv[2]),sys.argv[3].split(','); runs=sys.argv[4] if len(sys.argv)>4 else "8"
from war_greedy_lib import FULL,TOK,tal_for,setup
FULLL,tokmap,focus,fb,key=setup(spec)
ab=lambda t: tokmap.get(t,t)
tal=tal_for(spec,level)
sets=[[]]+[order[:i] for i in range(1,len(order)+1)]
rots={f"g{i}":[t for t in FULLL if ab(t) in s] for i,s in enumerate(sets)}
rots["g0"]=[["jabxxwar","rage > 500"]]
json.dump(rots,open(f"war_g_{spec}.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); p.update(json.loads(os.environ.get('WARX','{}'))); p[key]=f"war_g_{spec}.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
env=dict(os.environ,TALENTS=json.dumps(tal),SPEC=spec,FOCUS=focus)
out=subprocess.run(["./war_pr",".",str(level),"1","360",runs,"uncommon","5",fb,"brief","full,"+",".join(rots)],env=env,capture_output=True,text=True,check=True).stdout
v={l.split()[0]:float(l.split()[1]) for l in out.splitlines() if "%" in l}; base=[float(l.split()[-1]) for l in out.splitlines() if l.startswith("base")][0]
N=len(order)
def interp(pts,x):
    for (x0,y0),(x1,y1) in zip(pts,pts[1:]):
        if x<=x1: return y0+(y1-y0)*(x-x0)/(x1-x0) if x1>x0 else y1
    return pts[-1][1]
ln=interp([(10,2),(20,3),(40,4),(60,5)],level); rn=4+(level-10)*.08
tgt=lambda n: interp([(1,40),(ln,66.7),(rn,90),(N,100)],n)
worst=0
print(f"{spec} {level}: full {v['full']:.1f} = {v['full']/base:.3f} of base; swings alone {v['g0']/v['full']*100:.0f}%")
for i in range(1,N+1):
    s=v[f"g{i}"]/v['full']*100; d=s-tgt(i); worst=max(worst,abs(d))
    print(f"  {i:2d} {order[i-1]:9s} {s:5.1f}%  target {tgt(i):5.1f}  {d:+5.1f}")
print(f"  worst {worst:.1f}")
