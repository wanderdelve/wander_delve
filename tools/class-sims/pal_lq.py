"""pal_lq.py PARAMS [override]: per level, Avenger long-fight full (crit, 6 min) and quest pace (DIST 30, cooldown rule, crit)."""
import json,subprocess,os,sys
os.environ.setdefault("PALDIR","pal_s"); p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
S=[["renewpal","health < 50"],"sentnpal","hstrkpal",["rblowpal","has(sdowrapa) && !has(tlgdaypa)"],"smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"]
if os.environ.get("QS")=="old": S=[["renewpal","health < 50"],"sentnpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","hstrkpal","sweeppal"]
CD={"outpopal":24,"dowrapal":50,"llighpal":60}
GX=os.environ.get("GX","pal_lqx.json")
json.dump({"q0":S,**{f"q_{c}":[c]+S for c in CD}},open(GX,"w"))
subprocess.run(["python3","gen_pal.py",json.dumps(dict(p,extra=GX))],check=True)
T={10:(14.7,1.1,13.5),15:(20.8,1.15,15.7),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
TA=json.loads(os.environ.get("TA",json.dumps({"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"})))
def run(l,secs,runs,dist,fb,names):
    o=subprocess.run(["./pr_pal2",os.environ.get("PALDIR","pal_s"),str(l),"1",str(secs),str(runs),"uncommon",str(dist),str(fb),"brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":"crit","SPEC":"avenger","CLASS":"paladin","TALENTS":json.dumps({k:v for k,v in TA.items() if int(k)<=l})})
    if o.returncode: print(o.stderr[-400:]); sys.exit(1)
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
for l in [int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]:
    b=T[l][0]*T[l][1]; cds=[c for c,lv in CD.items() if lv<=l]
    L=run(l,360,6,5,0,"full")["full"]/b
    r=run(l,T[l][2]/T[l][1],60,30,1,",".join(["q0"]+[f"q_{c}" for c in cds]))
    q0=r["q0"]/b; best=max([r[f"q_{c}"]/b for c in cds],default=q0)
    q=2/(1/q0+1/best)
    print(f"{l}: long {L:.2f} quest {q:.2f} ratio {q/L:.2f} (none {q0:.2f} best {best:.2f})",flush=True)
