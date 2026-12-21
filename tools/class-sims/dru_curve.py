"""dru_curve.py PARAMS LEVELS: Fang's greedy build, full play's list filtered, best talents, haste gear, ./pr2."""
import json,subprocess,os,sys
base=json.load(open(sys.argv[1])); base.update(json.loads(os.environ.get("X","{}")))
LEARN={"clawxdru":10,"tearxdru":10,"bitexdru":10,"lungedru":12,"bleeddru":16,"frenzdru":24,"drinkdru":26,"scentdru":40,"packxdru":50,"redmndru":60}
CX={"lungedru":2,"frenzdru":2,"drinkdru":2,"packxdru":2,"redmndru":2}
from dru_curve_lib import T
FULL=["redmndru","packxdru","frenzdru",["drinkdru","energy < 30"],["lungedru","time < 1"],["scentdru","target.has(sbleedru) || target.has(sowndrux)"],
 ["bleeddru","points >= 5 && (!target.has(sbleedru) || (!has(tripwddr) && target.refreshable(sbleedru)))"],["tearxdru","target.refreshable(steardru) && points < 5"],["bitexdru","points >= 5"],"clawxdru"]
idof=lambda x:x[0] if isinstance(x,list) else x
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
def measure(L,sets):
    ex={f"s{i}":[x for x in FULL if idof(x) in S] for i,S in enumerate(sets)}
    json.dump(ex,open("dru_curve_extra.json","w"))
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_curve_extra.json"})],check=True)
    o=subprocess.run(["./pr2","dru",str(L),"1","360",os.environ.get("RUNS","8"),"uncommon","5","0","brief","full,"+",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L})})
    if o.returncode: print(o.stderr[-500:]); sys.exit(1)
    r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    return r["full"],[r[f"s{i}"] for i in range(len(sets))]
for L in [int(x) for x in sys.argv[2].split()]:
    kit=[a for a,l in LEARN.items() if l<=L]; S=[]; cur=0; cx=0; out=[]
    while len(S)<len(kit):
        cand=[a for a in kit if a not in S]
        full,v=measure(L,[S+[c] for c in cand])
        best=max(range(len(cand)),key=lambda i:(v[i]-cur)/CX.get(cand[i],1))
        S.append(cand[best]); cur=v[best]; cx+=CX.get(cand[best],1)
        out.append(f"{cand[best][:-3]} {cur/full*100:.0f}")
    b,m,_=T[L]
    print(L,f"full {full/b/m:.2f}:"," > ".join(out),flush=True)
