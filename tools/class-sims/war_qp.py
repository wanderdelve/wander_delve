"""war_qp.py PARAMS: quest pace by the rule: the quest rotation with no 1-2 min cooldown, and with the best one, averaged (one every other fight).
Longer cooldowns (War Cry, Dig In) are held. Worn gear, fights back, short fights as war_check2.sh. Destroyer against its target, Protector against the base line."""
import json,subprocess,sys,os
P=sys.argv[1]
D0=["angry","chargwar","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]
DR={"q0":D0,"qspree":["spreewar"]+D0,"qserr":["serrawar"]+D0,"qwarp":D0[:2]+["warp"]+D0[2:]}
P0=["chargwar","gpounwar","blockwar","disarwar","hobblwar","jabxxwar","sslamwar"]
PR={"q0":P0,"qhit":["hitbkwar"]+P0}
json.dump(DR,open("war_qp_d.json","w")); json.dump(PR,open("war_qp_p.json","w"))
p=json.load(open(P)); p['extra']="war_qp_d.json"; p['pextra']="war_qp_p.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
B={"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}
for spec,rows,rots,focus,mult in (("destroyer",[(10,12.3,1.10),(20,14.9,1.20),(30,15.1,1.25),(40,15.3,1.30),(50,15.5,1.35),(60,15.6,1.40)],DR,"crit",True),
                                  ("protector",[(10,13.5,1),(20,17.9,1),(30,18.9,1),(40,19.9,1),(50,20.9,1),(60,21.9,1)],PR,"versatility",False)):
    out=[]
    if spec not in os.environ.get('WARQS','destroyer,protector'): continue
    for l,secs,m in rows:
        if 'WARQL' in os.environ and str(l) not in os.environ['WARQL'].split(','): continue
        tal={k:v for k,v in (B if spec=="destroyer" else {"15":"theavyxx","45":"taftersx"}).items() if int(k)<=l}
        o=subprocess.run(["./war_pr",".",str(l),"1",str(secs),"200","worn","5","1","brief",",".join(rots)],env=dict(os.environ,TALENTS=json.dumps(tal),SPEC=spec,FOCUS=focus,BEFORE=os.environ.get("WAROPEN","opnxwar")),capture_output=True,text=True,check=True).stdout
        v={x.split()[0]:float(x.split()[1]) for x in o.splitlines() if "%" in x}; base=float([x for x in o.splitlines() if "base" in x][0].split()[-1])
        cds={k:v[k] for k in v if k!="q0"}; best=max(cds,key=cds.get)
        r=(v["q0"]+v[best])/2/base/m; Tt=secs/m; REST=8.5
        pace=(Tt+REST)/(Tt/r+REST)  # kills per time with 8.5 s rest a fight, against the target resting the same
        out.append(f"{l}: {pace:.2f} (no rest {r:.2f}, {best[1:]})")
    print(spec+": "+", ".join(out),flush=True)
