"""mag_tune.py PARAMS [override]: Elemental with talents. Each level: best gear and talent set for full, lean and reduced
each in their own best set; long fight against target, shares, quest pace."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
F=["","crit","haste","versatility"]
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
LV=[int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]
SETS={"bf":({"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"},[]),
      "ss":({"15":"tsecspmg","45":"twildfmg","55":"tqsentmg"},[]),
      "ssf":({"15":"tsecspmg","45":"twildfmg","55":"tstfrtmg"},[]),
      "bq":({"15":"tbackfmg","45":"tlongqmg","55":"tqsentmg"},[]),
      "simple":({"15":"tkindlmg","45":"tlongqmg","55":"tssentmg"},["fjoltmag","rstormmg"])}
if os.environ.get("SETS"): SETS={k:SETS[k] for k in os.environ["SETS"].split(",")}
def gen(drop): subprocess.run(["python3","gen_mage.py",json.dumps({**p,"drop":drop})],check=True)
def run(l,f,secs,runs,fb,names,tal,dist="30"):
    tal={k:v for k,v in tal.items() if int(k)<=l}
    o=subprocess.run(["./pr2",os.environ.get("MAGDIR","mag"),str(l),"1",str(secs),str(runs),os.environ.get("TIER","uncommon"),dist,str(fb),"brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps(tal)})
    if o.returncode: print(o.stderr[-400:]); sys.exit(1)
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
R={}
for s,(tal,drop) in SETS.items():
    gen(drop)
    for l in LV:
        for f in F:
            R[(s,l,f)]=run(l,f,360,int(os.environ.get("RUNS",6)),0,"full,lean,trim",tal)
        R[(s,l,'q')]=max(run(l,x,T[l][2]/T[l][1],60,1,"solo",tal,"12")["solo"] for x in F)
for l in LV:
    base,m,kt=T[l]
    best=lambda rot: max(((R[(s,l,f)][rot],s,f or "even") for s in SETS for f in F))
    fu,le,tr=best("full"),best("lean"),best("trim")
    q=max(R[(s,l,'q')] for s in SETS)
    print(f"{l}: full {fu[0]/base/m:.2f} ({fu[1]},{fu[2]}) | lean {le[0]/fu[0]*100:.0f}% ({le[1]}) trim {tr[0]/fu[0]*100:.0f}% ({tr[1]}) | quest {q/base/m:.2f}",flush=True)
