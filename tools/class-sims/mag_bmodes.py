"""mag_bmodes.py PARAMS MODE [levels]: Blood's greedy curve played in a weak-player mode ('' expert, blanket, late).
Each point: efficiency (expert full play's mana over this subset's in the normal fight) and fail rate (falls a fight
over the spike tests, scaled so expert full play nearly never fails: a pull of three elites (four from 50) with capped
mana, and a burst fight with a tank hit and an area hit every 30 s (15% and 5% before 30, 30% and 10% from 30))."""
import bloodmodel as b, json, sys
b.P.update(json.load(open(sys.argv[1]))); MODE=sys.argv[2] if len(sys.argv)>2 else ''
G=dict(vers=17.86); FT={"15":"bp","25":"fc","45":"rf","55":"so"}; CX=dict(sac=2,sh=2)
def P(**k): return dict(b.P,**G,tal=FT,mode=MODE,**k)
def eff(l,S,runs=20):
    b.ROT['sub']=set(S)|{"ext"}; s=[b.fight(l,'sub',x,P()) for x in range(runs)]
    return sum(v[0] for v in s)/runs, sum(v[1] for v in s)/runs
def fails(l,S,runs=30):
    b.ROT['sub']=set(S)|{"ext"}; f=0
    for x in range(runs):
        b.FALLS.clear(); b.fight(l,'sub',1000+x,P(pull=3 if l<50 else 4,nowipe=1,secs=999)); f+=len(b.FALLS)
        b.FALLS.clear(); b.fight(l,'sub',2000+x,P(burst=(30,.15,.05) if l<30 else (30,.3,.1),secs=120)); f+=len(b.FALLS)
    return f/runs/2
for l in [int(x) for x in (sys.argv[3] if len(sys.argv)>3 else "10 20 30 40 50 60").split()]:
    kit=[a for a in ("pulse","tr","sac","deep","rain","rh","sh") if b.LEARN[a]<=l]
    b.ROT['sub']=set(kit)|{"ext"}; s=[b.fight(l,'sub',x,dict(b.P,**G,tal=FT)) for x in range(20)]; expert=sum(v[0] for v in s)/20
    S=[]; out=[]
    while len(S)<len(kit):
        res={a:eff(l,S+[a]) for a in kit if a not in S}
        ok={a:v for a,v in res.items() if v[1]<0.1}
        prev=out[-1][1] if out and out[-1][2]<0.1 else 0
        a=max(ok,key=lambda a:(expert/ok[a][0]-prev)/CX.get(a,1)) if ok else min(res,key=lambda a:(res[a][1],res[a][0]))
        S.append(a); out.append((a,expert/res[a][0],res[a][1],fails(l,S)))
    print(f"{l} {MODE or 'expert'}: "+", ".join(f"{a} {e*100:.0f}%/{fr:.2f}"+("" if f<0.1 else "x") for a,e,f,fr in out),flush=True)
