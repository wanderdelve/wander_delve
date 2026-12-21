"""dru_pcd.py (from dru_pcurve) PARAMS LEVELS: Fang's greedy build from auto-attack, on one big target (pack 1) and a pack of 4, each its own greedy order."""
import json,subprocess,os,sys
base=json.load(open(sys.argv[1])); base.update(json.loads(os.environ.get("X","{}")))
LEARN={"clawxdru":10,"tearxdru":10,"bitexdru":10,"lungedru":12,"bleeddru":16,"spinxdru":20,"frenzdru":24,"drinkdru":26,"scentdru":40,"packxdru":50,"redmndru":60}
CX={"lungedru":2,"frenzdru":2,"drinkdru":2,"packxdru":2,"redmndru":2}
FULL=["redmndru","packxdru","frenzdru",["drinkdru","energy < 30"],["lungedru","time < 1"],["scentdru","target.has(sbleedru) || target.has(sowndrux)"],
 ["bleeddru","points >= 5 && (!target.has(sbleedru) || (!has(tripwddr) && target.refreshable(sbleedru)))"],["tearxdru","target.refreshable(steardru) && points < 5"],["bitexdru","points >= 5"],["spinxdru","points < 5"],"clawxdru"]
idof=lambda x:x[0] if isinstance(x,list) else x
FULL_S=[x for x in FULL if idof(x)!="spinxdru"]
FULL_P=[x for x in FULL if idof(x)!="clawxdru"]
fullfor=lambda pack:FULL_S if int(pack)==1 else FULL_P
NEVER=[["clawxdru","energy > 1000"]]
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
def measure(L,pack,sets):
    F=fullfor(pack); ex={f"s{i}":([x for x in F if idof(x) in S] or NEVER) for i,S in enumerate(sets)}
    ex["all"]=F
    json.dump(ex,open("dru_pcurve_extra.json","w"))
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_pcurve_extra.json"})],check=True)
    o=subprocess.run(["./pr2","dru",str(L),str(pack),"360",os.environ.get("RUNS","8"),"uncommon","5","0","brief",",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L})})
    if o.returncode: print(o.stderr[-500:]); sys.exit(1)
    r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    return r["all"],[r[f"s{i}"] for i in range(len(sets))]
L=int(sys.argv[2])
CDS=["frenzdru","drinkdru","packxdru","redmndru","lungedru","scentdru"]
for pack in (1,4):
    full,v=measure(L,pack,[[idof(x) for x in FULL if idof(x)!=c] for c in CDS])
    print(L,pack,f"full {full:.1f}:",", ".join(f"-{c[:5]} {100-x/full*100:+.1f}" for c,x in zip(CDS,v)),flush=True)
