"""atune.py PARAMS [override]: Avenger at each level, best gear focus: long-fight full against its target
(1.1 to 1.4 of the base line), lean and reduced shares, and quest pace (kill-time fights, the mob fighting back)."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
subprocess.run(["python3","gen_pal.py",json.dumps(p)],check=True)
F=["","crit","haste","versatility"]+(["mastery"] if os.environ.get("ALLF") else [])
T={10:(14.7,1.1,13.5),15:(20.8,1.15,15.6),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
LV=[int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]
def run(l,f,secs,runs,fb,names,spec="avenger"):
    o=subprocess.run([os.environ.get("PR","./pr2"),os.environ.get("PALDIR","pal"),str(l),"1",str(secs),str(runs),os.environ.get("TIER","uncommon"),"5",str(fb),"brief",names],capture_output=True,text=True,env={"TALENTS":json.dumps({k:v for k,v in json.loads(os.environ.get("TAL",'{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}')).items() if int(k)<=l}),**os.environ,"FOCUS":f,"SPEC":spec,"CLASS":"paladin"})
    if o.returncode: print(o.stderr[-400:]); sys.exit(1)
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
for l in LV:
    base,m,kt=T[l]; best=None
    for f in F:
        r=run(l,f,360,6,0,"full,lean,trim")
        if not best or r["full"]>best[1]["full"]: best=(f or "even",r)
    f,r=best
    q=max(run(l,x,kt/m,60,1,"solo")["solo"] for x in F)
    print(f"{l}: full {r['full']/base/m:.2f} of target ({f}) | lean {r['lean']/r['full']*100:.0f}% trim {r['trim']/r['full']*100:.0f}% | quest {q/base/m:.2f}",flush=True)
