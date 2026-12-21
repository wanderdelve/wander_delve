"""mag_bgreedy.py PARAMS [levels]: Blood's greedy build in the heal model, full play's priorities filtered to each subset.
Output is mana efficiency (full's mana over the subset's), counted once nobody falls (under 0.1 a fight)."""
import bloodmodel as b, json, sys
if __name__=="__main__": b.P.update(json.load(open(sys.argv[1])))
G=dict(vers=17.86); FT={"15":"bp","25":"fc","45":"rf","55":"so"}
CX=dict(sac=2,sh=2)
def run(l,S,runs=20):
    b.ROT['sub']=set(S)|{"ext"}
    s=[b.fight(l,'sub',x,dict(b.P,**G,tal=FT)) for x in range(runs)]
    return sum(v[0] for v in s)/runs, sum(v[1] for v in s)/runs
def curve(l):
    kit=[a for a in ("pulse","tr","sac","deep","rain","rh","sh") if b.LEARN[a]<=l]
    full,_=run(l,kit); S=[]; out=[]
    while len(S)<len(kit):
        res={a:run(l,S+[a]) for a in kit if a not in S}
        ok={a:v for a,v in res.items() if v[1]<0.1}
        prev=out[-1][1] if out and out[-1][2]<0.1 else 0
        if ok: a=max(ok,key=lambda a:(full/ok[a][0]-prev)/CX.get(a,1))
        else: a=min(res,key=lambda a:(res[a][1],res[a][0]))
        S.append(a); out.append((a,full/res[a][0],res[a][1]))
    return out
if __name__=="__main__":
  for l in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    print(f"{l}: "+", ".join(f"{a} {s*100:.0f}"+("" if f<0.1 else f" (falls {f:.1f})") for a,s,f in curve(l)),flush=True)
