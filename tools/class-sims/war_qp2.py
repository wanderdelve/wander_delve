"""war_qp2.py PARAMS: quest pace by the 2026-12-19 rule: total damage over total time across one fight with no 1-2 min cooldown and one with each such cooldown the level has.
Each fight kills the same health, so it is the harmonic mean of the fights' damage rates.
Longer cooldowns (War Cry, Dig In) are held. Worn gear, fights back, short fights as war_check2.sh. Destroyer against its target, Protector against the base line."""
import json,subprocess,sys,os
P=sys.argv[1]
D0=["angry","chargwar","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]
DR={"q0":D0,"qspree":["spreewar"]+D0,"qserr":["serrawar"]+D0,"qwarp":D0[:2]+["warp"]+D0[2:],"qhit":["hitbkwar"]+D0}
# Warpath resets on a kill, so from 60 it's ready at the start of every quest fight: each fight presses it.
for k in ["q0","qspree","qserr","qhit"]: DR[k+"w"]=[x for x in DR[k][:DR[k].index("chargwar")+1]]+["warp"]+DR[k][DR[k].index("chargwar")+1:]
del DR["qwarp"]
LV={"qspree":24,"qserr":50,"qhit":46,"q0w":60,"qspreew":60,"qserrw":60,"qhitw":60}
P0=["chargwar","gpounwar","blockwar","disarwar","hobblwar","jabxxwar","sslamwar"]
PR={"q0":P0,"qhit":["hitbkwar"]+P0}
json.dump(DR,open("war_qp_d.json","w")); json.dump(PR,open("war_qp_p.json","w"))
p=json.load(open(P)); p['extra']="war_qp_d.json"; p['pextra']="war_qp_p.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
B=json.loads(os.environ.get("WARQB",'{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}'))
for spec,rows,rots,focus,mult in (("destroyer",[(10,12.3,1.10),(20,14.9,1.20),(30,15.1,1.25),(40,15.3,1.30),(50,15.5,1.35),(60,15.6,1.40)],DR,"crit",True),
                                  ("protector",[(10,13.5,1),(20,17.9,1),(30,18.9,1),(40,19.9,1),(50,20.9,1),(60,21.9,1)],PR,"versatility",False)):
    out=[]
    if spec not in os.environ.get('WARQS','destroyer,protector'): continue
    for l,secs,m in rows:
        if 'WARQL' in os.environ and str(l) not in os.environ['WARQL'].split(','): continue
        tal={k:v for k,v in (B if spec=="destroyer" else {"15":"theavyxx","45":"taftersx"}).items() if int(k)<=l}
        o=subprocess.run(["./war_pr",".",str(l),"1",str(secs),"200","worn","5","1","brief",",".join(rots)],env=dict(os.environ,TALENTS=json.dumps(tal),SPEC=spec,FOCUS=focus,BEFORE=os.environ.get("WAROPEN","opnxwar")),capture_output=True,text=True,check=True).stdout
        v={x.split()[0]:float(x.split()[1]) for x in o.splitlines() if "%" in x}; base=float([x for x in o.splitlines() if "base" in x][0].split()[-1])
        fights=[k for k in v if LV.get(k,0)<=l and (l<60 or spec!="destroyer" or k.endswith("w"))]
        rs=[v[k]/base/m for k in fights]; Tt=secs/m; REST=8.5
        r=len(rs)/sum(1/x for x in rs)  # no rest: total damage over total fight time
        pace=len(rs)*(Tt+REST)/sum(Tt/x+REST for x in rs)  # with 8.5 s rest a fight, against the target resting the same
        best="+".join(k[1:] for k in fights if k!="q0") or "none"
        out.append(f"{l}: {pace:.2f} (no rest {r:.2f}, {best}"+(" "+" ".join(f"{k}={x:.2f}" for k,x in zip(fights,rs)) if os.environ.get("WARQV") else "")+f")")
    print(spec+": "+", ".join(out),flush=True)
