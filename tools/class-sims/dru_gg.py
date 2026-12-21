"""dru_gg.py JSON-OVERRIDES [levels]: skilled, blanket and late full play: efficiency vs skilled, normal-fight falls, spike fail rate."""
import healmodel as h,json,sys,os
h.P.update(json.load(open(os.environ.get('LF','life_talents.json')))); h.P.update(gvers=17.86); h.P.update(json.loads(sys.argv[1]))
TAL={10:(),20:('rising',),30:('rising','well'),40:('rising','well'),50:('sap','clean','wind'),60:('sap','clean','wind','steady')}
RUNS=20
def mana(L,rot,P):
    s=[h.fight(L,rot,x,P) for x in range(RUNS)]; return sum(v[0] for v in s)/RUNS,sum(v[1] for v in s)/RUNS
def fail(L,rot,P):
    bu,n=(1.75,3) if L<30 else (2.0,4)
    b=sum(h.fight(L,rot,x,dict(P,burst=bu,secs=120))[1] for x in range(RUNS))/RUNS
    return (b+(1-h.pull(L,rot,n,P,runs=40)))/2
for L in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    base=dict(h.P,tal=TAL[L]); sk,_=mana(L,'full',base); out=[]
    for m in ('','blanket','late'):
        P=dict(base,mode=m); mm,fa=mana(L,'full',P); out.append(f"{m or 'skilled'} {sk/mm*100:.0f}%/falls {fa:.2f}/f{fail(L,'full',P):.2f}")
    print(L," | ".join(out),flush=True)
