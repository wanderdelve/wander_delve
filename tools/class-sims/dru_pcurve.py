"""dru_pcurve.py PARAMS LEVELS: Fang's greedy build from auto-attack, on one big target (pack 1) and a pack of 4, each its own greedy order."""
import json,subprocess,os,sys
base=json.load(open(sys.argv[1])) if __name__=="__main__" else {}
LEARN={"clawxdru":10,"tearxdru":int(os.environ.get("TEARLV","10")),"bitexdru":10,"lungedru":12,"bleeddru":16,"spinxdru":int(os.environ.get("SPINLV","20")),"frenzdru":24,"drinkdru":26,"scentdru":40,"packxdru":50,"redmndru":60}
CX={"lungedru":2,"frenzdru":2,"drinkdru":2,"packxdru":2,"redmndru":2}
FULL=["redmndru","packxdru","frenzdru",["drinkdru","energy < 30"],["lungedru","time < 1"],["scentdru","target.has(sbleedru) || target.has(sowndrux)"],
 ["bleeddru","points >= 5 && (!target.has(sbleedru) || (!has(tripwddr) && target.refreshable(sbleedru)))"],["tearxdru","target.refreshable(steardru) && points < 5"],["bitexdru","points >= 5"],["spinxdru","points < 5"],["clawxdru",os.environ.get("CLAWPOOL","energy > 80 || has(sfrenzdr)")]]
idof=lambda x:x[0] if isinstance(x,list) else x
FULL_S=[x for x in FULL if idof(x)!="spinxdru"]
FULL_P=[("spinxdru" if idof(x)=="spinxdru" else x) for x in FULL if idof(x) not in ("clawxdru",) + tuple(os.environ.get("PDROP","tearxdru").split(","))]
fullfor=lambda pack,L=99:FULL_S if int(pack)==1 or int(L)<int(os.environ.get("SPINLV","20")) else FULL_P
NEVER=[["clawxdru","energy > 1000"]]
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
def measure(L,pack,sets):
    F=fullfor(pack,L); ex={f"s{i}":([x for x in F if idof(x) in S] or NEVER) for i,S in enumerate(sets)}
    ex["all"]=F
    json.dump(ex,open("dru_pcurve_extra.json","w"))
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_pcurve_extra.json"})],check=True)
    o=subprocess.run([os.environ.get("PR","./pr2"),"dru",str(L),str(pack),"360",os.environ.get("RUNS","8"),"uncommon","5","0","brief",",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L})})
    if o.returncode: print(o.stderr[-500:]); sys.exit(1)
    r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    return r["all"],[r[f"s{i}"] for i in range(len(sets))]
if __name__=="__main__":
 for L in [int(x) for x in sys.argv[2].split()]:
   for pack in [int(x) for x in os.environ.get("PACKS","1 4").split()]:
     kit=[a for a,l in LEARN.items() if l<=L and a in [idof(x) for x in fullfor(pack,L)]]
     full,v=measure(L,pack,[[]]); S=[]; cur=v[0]; out=[f"auto {cur/full*100:.0f}"]
     while len(S)<len(kit):
         cand=[a for a in kit if a not in S]
         full,v=measure(L,pack,[S+[c] for c in cand])
         best=max(range(len(cand)),key=lambda i:(v[i]-cur)/CX.get(cand[i],1))
         S.append(cand[best]); cur=v[best]
         out.append(f"{cand[best][:-3]} {cur/full*100:.0f}")
     print(L,"single" if pack==1 else "pack4",f"full {full:.1f}:"," > ".join(out),flush=True)
