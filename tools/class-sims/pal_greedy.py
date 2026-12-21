"""pal_greedy.py PARAMS SPEC LEVELS: the greedy build, one ability at a time, each the best gain per complexity.
Output: damage (Avenger) or threat (Defender) in a long fight, best talents, winning gear, ./pr2."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); spec=sys.argv[2]; LV=[int(x) for x in sys.argv[3].split()]
LEARN={"hstrkpal":1,"rblowpal":2,"renewpal":6,"smitepal":10,"fervrpal":p.get("fervlv",10),"sweeppal":p.get("sweeplv",20),"outpopal":24,"ringxpal":30,"sentnpal":40,"dowrapal":50,"llighpal":60,
       "swdefpal":10,"rshldpal":24,"unbrkpal":30}
CX={"outpopal":2,"dowrapal":2,"llighpal":2,"unbrkpal":2}
if spec=="avenger":
    FULL=["dowrapal","outpopal","llighpal","sentnpal","hstrkpal",["rblowpal","has(sdowrapa) && !has(tlgdaypa)"],"smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"]
    TAL={"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}; FOC=os.environ.get("FOC","crit"); FB="0"
    if os.environ.get("MODE")=="pack": FULL=["dowrapal","outpopal","llighpal","sentnpal","sweeppal","ringxpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","hstrkpal"]
else:
    FULL=["unbrkpal",["rshldpal","!has(srshldpa)"],"hstrkpal","rblowpal","swdefpal"]
    TAL={"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}; FOC=os.environ.get("FOC","crit"); FB="1"
BASE="pack" if os.environ.get("MODE")=="pack" else "full"; PACKN=os.environ.get("PACKN","4" if os.environ.get("MODE")=="pack" else "1")
name=lambda a: a if isinstance(a,str) else a[0]
def rot(S): return [a for a in FULL if name(a) in S]
def run(rots,l):
    json.dump(rots,open(os.environ.get("GX","pal_gx.json"),"w"))
    q=dict(p,extra=os.environ.get("GX","pal_gx.json")) if spec=="avenger" else dict(p,dextra=os.environ.get("GX","pal_gx.json"))
    subprocess.run(["python3","gen_pal.py",json.dumps(q)],check=True)
    o=subprocess.run([os.environ.get("PR","./pr2"),os.environ.get("PALDIR","pal"),str(l),PACKN,"360",os.environ.get("RUNS","16"),"uncommon","5",FB,"brief",",".join([BASE]+list(rots))],capture_output=True,text=True,env={**os.environ,"FOCUS":FOC,"SPEC":spec,"CLASS":"paladin","TALENTS":json.dumps(TAL)})
    if o.returncode: print(o.stderr[-500:]); sys.exit(1)
    return {x.split()[0]:(float(x.split()[1]),float(x.split()[-1])) for x in o.stdout.splitlines() if "%" in x}
for l in LV:
    kit=[k for k in dict.fromkeys(name(a) for a in FULL) if LEARN[k]<=l]
    S=[]; cur=0; out=[]
    while len(S)<len(kit):
        cand={f"c_{k}":S+[k] for k in kit if k not in S}
        rs={n:rot(s) for n,s in cand.items()}
        if not S: rs["none"]=[["renewpal","health < 1"]]
        r=run(rs,l); (ft,fk)=r[BASE]
        if not S: out.append(f"auto {r['none'][0]/ft*100:.0f}" + (f"/{r['none'][1]/fk*100:.0f}" if spec=="defender" else ""))
        sc=lambda n: r[n][0]/ft*100 + (fk/r[n][1]*100 if spec=="defender" else 0)
        best=max(cand,key=lambda n:(sc(n)-cur)/(1 if not S else CX.get(n[2:],1)))
        S=cand[best]; cur=sc(best)
        out.append(f"{best[2:]} {r[best][0]/ft*100:.0f}" + (f"/{r[best][1]/fk*100:.0f}" if spec=="defender" else ""))
    print(f"{l}: "+", ".join(out),flush=True)
