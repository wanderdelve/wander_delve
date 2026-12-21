"""pal_dquest.py PARAMS [RUNS]: quest pace in botsim, solo against one mob from DIST ft (30). Defender opens with Rush In
from 20 (walks in at 10); Avenger plays its solo list (no cooldowns) as a check on the probe. Pace is the mob's health
over the whole time to kill, run-in counted, against the quest line (base times the level's multiplier)."""
import json,subprocess,sys,os,statistics as st
P=sys.argv[1]; runs=sys.argv[2] if len(sys.argv)>2 else "20"
u=lambda a,c=None: {"use":a,"if":c} if c else {"use":a}
U=lambda a: u(*a) if isinstance(a,list) else u(a)
BR=json.loads(os.environ.get("AT","{}")).get("45")=="tstsenpa"
S=[["renewpal","health < 50"]]+([] if BR else ["sentnpal"])+["hstrkpal",["rblowpal","has(sdowrapa) && !has(tlgdaypa)"],"smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"]
D=[["renewpal","health < 50"],["rshldpal","!has(srshldpa)"],"hstrkpal","rblowpal","swdefpal"]
rots=[{"name":"dq","spec":"defender","for":"tanking","lists":{"main":[U(a) for a in [["rushipal","time < 1"]]+D]}},
      {"name":"dqn","spec":"defender","for":"tanking","lists":{"main":[U(a) for a in D]}},
      {"name":"aq","spec":"avenger","for":"damage","lists":{"main":[U(a) for a in S]}}]
CD={"outpopal":24,"dowrapal":50,"llighpal":60}
rots+=[{"name":f"aq_{c}","spec":"avenger","for":"damage","lists":{"main":[U(a) for a in [c]+S]}} for c in CD]
json.dump({"class":"stock-system:paladin","rotations":rots,"focuses":[{"name":"crit","weights":{"critRating":1}}]},open("pal_dqrot.json","w"))
subprocess.run(["python3","gen_pal.py",open(P).read()],check=True)
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
here=os.getcwd()
for l in [int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]:
    out=[]
    AT=json.loads(os.environ.get("AT",'{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}')); av={}
    for spec,rot,tal in [("defender","dq" if l>=20 and not os.environ.get("NORUSH") else "dqn",{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}),("avenger","aq",AT)]+[("avenger",f"aq_{c}",AT) for c,lv in CD.items() if lv<=l]:
        if spec=="avenger" and not os.environ.get("AV"): continue
        if spec=="defender" and os.environ.get("NODEF"): continue
        cfg={"world":"pal_pk/fixture-world","class":"stock-system:paladin","level":l,"specialization":spec,
             "talents":{k:v for k,v in tal.items() if int(k)<=l},"typical":{"quality":"uncommon","focus":{"critRating":1}},
             "creature":"gobl0001","creatureLevel":l,"distance":int(os.environ.get("DIST","30")),"arena":200,"limit":300,"sloppiness":"perfect",
             "bot":{"rotation":rot,"rotations":f"{here}/pal_dqrot.json"}}
        json.dump(cfg,open("pal_dqcfg.json","w"))
        o=subprocess.run(["war_target/release/wanderdelve-botsim","--runs",runs,"--json","pal_dqcfg.json"],env=dict(os.environ,DELVE_PACKAGES=f"{here}/pal_pk"),capture_output=True,text=True)
        if o.returncode: print(o.stderr[-2000:]); sys.exit(1)
        d=json.loads(o.stdout[o.stdout.index('{'):]); R=d["runs"]
        hp=st.mean(r["damageDealt"] for r in R); tk=st.mean(r["timeToKill"] for r in R)
        if spec=="avenger": av[rot]=hp/tk/(T[l][0]*T[l][1]); continue
        out.append(f"{spec} {hp/tk/(T[l][0]*T[l][1]):.2f} (kill {tk:.1f}s, quest fight {T[l][2]/T[l][1]:.1f}s, engage {st.mean(r['engage'] for r in R):.1f}s)")
    if av:
        cd=[v for k,v in av.items() if k!="aq"]; q=2/(1/av["aq"]+1/max(cd)) if cd else av["aq"]
        out.append(f"avenger {q:.2f} (none {av['aq']:.2f}"+"".join(f", {k[3:7]} {v:.2f}" for k,v in av.items() if k!="aq")+")")
    print(f"{l}: "+" | ".join(out),flush=True)
