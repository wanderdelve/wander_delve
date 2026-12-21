"""Coordinate search of Fang numbers at one level to fit the target curve, fixed greedy order."""
import json,subprocess,os,sys,random
from dru_curve_lib import FULL,idof,T
L=int(sys.argv[1]); base=json.load(open(sys.argv[2])); start=json.loads(sys.argv[3]); order=json.loads(sys.argv[4]); target=json.loads(sys.argv[5])
space=json.loads(sys.argv[6]); iters=int(sys.argv[7])
TAL={k:v for k,v in {"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}.items() if int(k)<=L}
def ev(p):
    sets=[order[:i] for i in range(1,len(order))]
    ex={f"s{i}":[x for x in FULL if idof(x) in S] for i,S in enumerate(sets)}
    fn=f"dru_cs_{os.getpid()}.json"; json.dump(ex,open(fn,"w"))
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**p,"extra":fn})],check=True)
    o=subprocess.run(["./pr2","dru",str(L),"1","360","8","uncommon","5","0","brief","full,"+",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps(TAL)})
    r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    b,m,_=T[L]; f=r["full"]/b/m; sh=[r[f"s{i}"]/r["full"]*100 for i in range(len(sets))]
    err=sum((a-t)**2 for a,t in zip(sh,target))+ (400*(f-1))**2
    return err,f,sh
best=dict(start); be,bf,bs=ev(best); print("start",round(be),round(bf,2),[round(x) for x in bs],flush=True)
R=random.Random(1)
for it in range(iters):
    k=R.choice(list(space)); lo,hi=space[k]; p=dict(best)
    if k.startswith("fmul"):
        fm=[list(x) for x in p["fmul"]]; i=[j for j,(l,_) in enumerate(fm) if l==L][0]; fm[i][1]=round(min(hi,max(lo,fm[i][1]*R.uniform(.85,1.15))),3); p["fmul"]=fm
    else: p[k]=round(min(hi,max(lo,p.get(k,base.get(k))*R.uniform(.75,1.3))),3)
    e,f,s=ev(p)
    if e<be: best,be=p,e; print(it,round(e),round(f,2),[round(x) for x in s],{k:p[k]},flush=True)
print(json.dumps(best))
