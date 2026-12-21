"""thr.py PARAMS: Protector's threat against a full-play Destroyer focusing the same target, equal gear (each in its
best focus), sustained (360 s) and opening (first 5 s). Shows tank threat over the dealer's, after the 1.1 a dealer
needs to pull: over 1.00 holds."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); subprocess.run(["python3","gen_pal.py",json.dumps(p)],check=True)
TAL={20:{"15":"theavyxx","25":"tangryxx"},30:{"15":"theavyxx","25":"tangryxx"},40:{"15":"theavyxx","25":"tangryxx"},50:{"15":"theavyxx","25":"tangryxx","45":"texposed"},60:{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}}
def lead(l):
    pts=p['pthreat']; v=pts[0][1]
    for a,m in pts:
        if l>=a: v=m
    return v
def run(spec,l,secs,names,fb,runs,tal={}):
    best={}
    for f in ["crit","versatility",""]:
        o=subprocess.run(["./pr","pal",str(l),"1",str(secs),str(runs),"uncommon","5",str(fb),"brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":spec,"CLASS":"paladin","TALENTS":json.dumps(tal)})
        for x in o.stdout.splitlines():
            if "%" in x:
                w=x.split(); best[w[0]]=max(best.get(w[0],0),float(w[4]))  # high (above 20%)
    return best
for l in [10,20,30,40,50,60]:
    d=run("avenger",l,360,"full",0,6,{})["full"]; d5=run("avenger",l,5,"full",0,40,{})["full"]
    t=run("defender",l,360,"full,lean",1,6); t5=run("defender",l,5,"full,lean",1,40)
    L=lead(l); ox=p.get('dopen',2.5) if l>=20 else 1; lx=ox if l>=60 else 1
    print(f"{l}: sustained full {t['full']*L*1.1/d:.2f} lean {t['lean']*L*1.1/d:.2f} | opening full {t5['full']*L*ox*1.1/d5:.2f} lean {t5['lean']*L*lx*1.1/d5:.2f}",flush=True)
