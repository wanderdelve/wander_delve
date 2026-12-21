"""dru_break2.py [levels]: breaking point per rotation with each rotation's own best talents (all combinations). SECS 60 default."""
import os; os.environ.setdefault('SECS','60')
import itertools,sys,dru_break as b
TIERS={15:['rising','fbark','sap'],25:['clean','tithe','well'],45:['late','seed','wind'],55:['steady','qseason','downpour']}
for L in [int(x) for x in (sys.argv[1] if len(sys.argv)>1 else "30 60").split()]:
    opts=[v for k,v in TIERS.items() if k<=L]; best={}
    for rot in ("full","trim","lean"):
        res=[]
        for combo in itertools.product(*opts):
            b.TAL[L]=combo; res.append((b.bp(L,rot),combo))
        res.sort(reverse=True); best[rot]=res[0]
        print(L,rot,"best",res[0][1],f"{res[0][0]:.2f}x","| shipped-set",f"{dict((c,v) for v,c in res)[b.TAL0[L]]:.2f}x",flush=True)
    f=best['full'][0]; print(L,f"own talents: reduced {best['trim'][0]/f*100:.0f}%, lean {best['lean'][0]/f*100:.0f}%",flush=True)
