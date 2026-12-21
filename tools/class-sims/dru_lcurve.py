"""dru_lcurve.py [levels]: Life's greedy build in the heal model; full play's rules filtered to the set."""
import healmodel as h,json,os,sys
h.P.update(json.load(open(os.environ.get('LF','life_talents.json')))); h.P.update(gvers=round(20/1.12,2)); h.P.update(json.loads(os.environ.get('X','{}')))
TAL={10:(),20:('rising',),30:('rising','well'),40:('rising','well'),50:('sap','clean','wind'),60:('sap','clean','wind','steady')}
CX={'lw':2,'oak':2,'grow':2,'ever':2}
RUNS=int(os.environ.get('RUNS',30))
def run(L,S,tal):
    h.ROT['sub']=set(S)|{'shieldx'}
    P=dict(h.P,tal=tal); s=[h.fight(L,'sub',x,P) for x in range(RUNS)]
    f=sum(v[1] for v in s)/RUNS
    if f<=.05 and os.environ.get('PULL'): f=max(f,(1-h.pull(L,'sub',3,P,runs=40))*.5)
    return sum(v[0] for v in s)/RUNS,f
for L in [int(x) for x in (sys.argv[1] if len(sys.argv)>1 else "10 20 30 40 50 60").split()]:
    tal=TAL[L]; kit=[k for k,l in h.LEARN.items() if l<=L and k!='shieldx' and not (k=='bark' and 'sap' in tal) and not (k=='harv' and 'wind' in tal)]
    full,ff=run(L,kit,tal); S=[]; cur=(0,99); out=[]
    while len(S)<len(kit):
        res={c:run(L,S+[c],tal) for c in kit if c not in S}
        def score(c):
            m,f=res[c]; ok=f<=.05
            return (ok, (full/m-(full/cur[0] if cur[1]<=.05 else 0))/CX.get(c,1) if ok else -f)
        c=max(res,key=score); S.append(c); cur=res[c]
        out.append(f"{c} {full/cur[0]*100:.0f}" if cur[1]<=.05 else f"{c} falls{cur[1]:.1f}")
    print(L,f"full falls {ff:.2f}:"," > ".join(out),flush=True)
