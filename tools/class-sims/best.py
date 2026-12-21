"""best.py PARAMS.json [override json]: every level in every gear focus with every build. Shows the best of each
rotation, lean and reduced as shares of the best full, and solo against the target in the winning gear."""
import json,subprocess,os,sys,itertools
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
TIER=os.environ.get("TIER","uncommon")
B=[dict(zip(("15","25","45","55"),x)) for x in itertools.product(("theavyxx","tquickxx"),("tangryxx",),("texposed",),("topenwxx","trestlxx"))]
F=["","crit","haste","mastery","versatility"] if os.environ.get("ALLF") else ["","crit","versatility"]
def run(l,f,b,secs,runs,gear,fb,names):
    o=subprocess.run(["./pr",".",str(l),"1",str(secs),str(runs),gear,"5",str(fb),"brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"TALENTS":json.dumps(b)})
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
T={10:(14.7,1.1,12.3),20:(27,1.2,14.9),30:(50.5,1.25,15.1),40:(76.6,1.3,15.3),50:(106,1.35,15.5),60:(139.4,1.4,15.6)}
for l,(base,m,t) in T.items():
    best={}
    for f in F:
        for b in (B if l>=20 else [{}]):
            for k,v in run(l,f,b,360,8,TIER,0,"full,lean,trim").items():
                if v>best.get(k,(0,))[0]: best[k]=(v,f or "even",b)
    solo=max((run(l,f,b,t,96,"worn",1,"solo").get("solo",0),f or "even") for f in F for b in (B if l>=20 else [{}]))
    g=lambda k:f"{best[k][0]/best['full'][0]*100:.0f}% ({best[k][1]},{best[k][2].get('15','')[1:6]},{best[k][2].get('55','')[1:6]})"
    print(l,f"full {best['full'][0]:.1f} {g('full')} | lean {g('lean')} | trim {g('trim')} | solo {solo[0]/base/m:.2f} {solo[1]}",flush=True)
