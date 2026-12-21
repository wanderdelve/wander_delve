"""pal_quest.py PARAMS: quest pace by the user's rule: one 1-2 minute cooldown every other fight. Avenger: half the
fights reduced play alone, half with one of Outpouring, Day of Wrath or Last Light (averaged over those it has).
Defender: reduced play with Raised Shield; its only 1-2 minute cooldown, Unbroken, does no damage. Against the
quest target (base line times the level's multiplier, at the level's kill time)."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
S=[["renewpal","health < 50"],"sentnpal","hstrkpal",["rblowpal","has(sdowrapa) && !has(tlgdaypa)"],"smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"]
CD={"outpopal":24,"dowrapal":50,"llighpal":60}
json.dump({"q0":S,**{f"q_{c}":[c]+S for c in CD}},open("pal_qx.json","w"))
json.dump({"q0":[["rushipal","time < 1"],["renewpal","health < 50"],["rshldpal","!has(srshldpa)"],"hstrkpal","rblowpal","swdefpal"],"q0n":[["renewpal","health < 50"],["rshldpal","!has(srshldpa)"],"hstrkpal","rblowpal","swdefpal"]},open("pal_qdx.json","w"))
subprocess.run(["python3","gen_pal.py",json.dumps(dict(p,extra="pal_qx.json",dextra="pal_qdx.json"))],check=True)
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
TA={"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}; TD={"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}
def run2(spec,l,names,tal,key=None):
    return run(spec,l,names,tal,key or names.split(",")[0])
def run(spec,l,names,tal,key="q0"):
    best={}
    for f in ["crit","haste","versatility"]:
        o=subprocess.run([os.environ.get("PR","./pr2"),os.environ.get("PALDIR","pal"),str(l),"1",str(T[l][2]/T[l][1]),"60","uncommon",os.environ.get("DIST","5"),"1","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":spec,"CLASS":"paladin","TALENTS":json.dumps({k:v for k,v in tal.items() if int(k)<=l})})
        if o.returncode: print(o.stderr[-400:]); sys.exit(1)
        r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
        if not best or r[key]>best[key]: best=r
    return best
for l in [int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]:
    b=T[l][0]*T[l][1]; cds=[c for c,lv in CD.items() if lv<=l]
    r=run("avenger",l,",".join(["q0"]+[f"q_{c}" for c in cds]),TA)
    q0=r["q0"]/b; qc={c:r[f"q_{c}"]/b for c in cds}
    q=2/(1/q0+1/max(qc.values())) if qc else q0
    dn="q0" if l>=20 and not os.environ.get("NORUSH") else "q0n"; dd=run2("defender",l,dn,TD); d=dd[dn]/b
    R=float(os.environ.get("REST","8.5")); Tt=T[l][2]/T[l][1]
    fights=[q0]+([max(qc.values())] if qc else [q0])
    qr=(Tt+R)/(sum(Tt/x for x in fights)/2+R); dr=(Tt+R)/(Tt/d+R) if d else 0
    print(f"{l}: with rest avenger {qr:.2f} defender {dr:.2f} | fights only: avenger {q:.2f} (none {q0:.2f}"+"".join(f", {c[:4]} {v:.2f}" for c,v in qc.items())+f") | defender {d:.2f}",flush=True)
