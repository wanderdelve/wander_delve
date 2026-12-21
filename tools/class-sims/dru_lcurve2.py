"""dru_lcurve2.py MODE [levels]: Life's greedy build in a weak-player mode; efficiency (mana share vs skilled full) and fail rate (spike tests)."""
import healmodel as h,json,os,sys
h.P.update(json.load(open(os.environ.get('LF','life_talents.json')))); h.P.update(gvers=17.86)
TAL={10:(),20:('rising',),30:('rising','well'),40:('rising','well'),50:('sap','clean','wind'),60:('sap','clean','wind','steady')}
CX={'lw':2,'oak':2,'grow':2,'ever':2}
MODE=sys.argv[1] if sys.argv[1]!='skilled' else ''; RUNS=20
def mana(L,rot,P):
    s=[h.fight(L,rot,x,P) for x in range(RUNS)]; return sum(v[0] for v in s)/RUNS,sum(v[1] for v in s)/RUNS
def fail(L,rot,P):
    bu,n=(1.75,3) if L<30 else (2.0,4)
    b=sum(h.fight(L,rot,x,dict(P,burst=bu,secs=120))[1] for x in range(RUNS))/RUNS
    return (b+(1-h.pull(L,rot,n,P,runs=40)))/2
for L in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    tal=TAL[L]; base=dict(h.P,tal=tal)
    kit=[k for k,l in h.LEARN.items() if l<=L and k!='shieldx' and not (k=='bark' and 'sap' in tal) and not (k=='harv' and 'wind' in tal)]
    full,_=mana(L,'full',base); ffail=fail(L,'full',base)
    P=dict(base,mode=MODE); S=[]; cur=None; out=[]
    while len(S)<len(kit):
        res={}
        for c in kit:
            if c in S: continue
            h.ROT['sub']=set(S+[c])|{'shieldx'}; res[c]=mana(L,'sub',P)
        def score(c):
            m,f=res[c]
            if f>.05: return (0,-f)
            return (1,(full/m-(full/cur[0] if cur and cur[1]<=.05 else 0))/CX.get(c,1))
        c=max(res,key=score); S.append(c); cur=res[c]
        h.ROT['sub']=set(S)|{'shieldx'}; fr=fail(L,'sub',P)
        out.append(f"{c} {full/cur[0]*100:.0f}%/f{fr:.2f}" if cur[1]<=.05 else f"{c} (falls {cur[1]:.1f})/f{fr:.2f}")
    print(MODE or 'skilled',L,f"full fail {ffail:.2f}:"," > ".join(out),flush=True)
