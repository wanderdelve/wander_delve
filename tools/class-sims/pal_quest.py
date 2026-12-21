"""pal_quest.py PARAMS: quest pace by the user's rule: one 1-2 minute cooldown every other fight. Avenger: half the
fights reduced play alone, half with one of Outpouring, Day of Wrath or Last Light (averaged over those it has).
Defender: reduced play with Raised Shield; its only 1-2 minute cooldown, Unbroken, does no damage. Against the
quest target (base line times the level's multiplier, at the level's kill time)."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
S=[["renewpal","health < 50"],"sentnpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","hstrkpal","sweeppal"]
CD={"outpopal":24,"dowrapal":50,"llighpal":60}
json.dump({"q0":S,**{f"q_{c}":[c]+S for c in CD}},open("pal_qx.json","w"))
json.dump({"q0":[["renewpal","health < 50"],["rshldpal","!has(srshldpa)"],"hstrkpal","rblowpal","swdefpal"]},open("pal_qdx.json","w"))
subprocess.run(["python3","gen_pal.py",json.dumps(dict(p,extra="pal_qx.json",dextra="pal_qdx.json"))],check=True)
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
TA={"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}; TD={"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}
def run(spec,l,names,tal):
    best={}
    for f in ["crit","haste","versatility"]:
        o=subprocess.run([os.environ.get("PR","./pr2"),os.environ.get("PALDIR","pal"),str(l),"1",str(T[l][2]/T[l][1]),"60","uncommon","5","1","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":spec,"CLASS":"paladin","TALENTS":json.dumps({k:v for k,v in tal.items() if int(k)<=l})})
        if o.returncode: print(o.stderr[-400:]); sys.exit(1)
        r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
        if not best or r["q0"]>best["q0"]: best=r
    return best
for l in [int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]:
    b=T[l][0]*T[l][1]; cds=[c for c,lv in CD.items() if lv<=l]
    r=run("avenger",l,",".join(["q0"]+[f"q_{c}" for c in cds]),TA)
    q0=r["q0"]/b; qc={c:r[f"q_{c}"]/b for c in cds}
    q=(q0+sum(qc.values())/len(qc))/2 if qc else q0
    d=run("defender",l,"q0",TD)["q0"]/b
    print(f"{l}: avenger {q:.2f} (none {q0:.2f}"+"".join(f", {c[:4]} {v:.2f}" for c,v in qc.items())+f") | defender {d:.2f}",flush=True)
