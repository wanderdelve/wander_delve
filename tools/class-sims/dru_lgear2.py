import healmodel as h,json
h.P.update(json.load(open('life_talents.json')))
def dim(p):
    out,at=0,0
    for step,c in ((30,1),(39,.9),(47,.8),(54,.7),(66,.6),(126,.5)):
        if p<=at: break
        out+=(min(p,step)-at)*c; at=step
    return out
B={30:('sap','clean'),60:('sap','clean','wind','downpour')}
for L in (60,30):
  for tier,raw in (("quest",20),("epic+100",41.8)):
    pts=lambda r,price: dim(r/price)
    G={"even":dict(gcrit=pts(raw/2,1),ghaste=pts(raw/2,.94)),"crit":dict(gcrit=pts(raw,1)),"haste":dict(ghaste=pts(raw,.94)),"versatility":dict(gvers=pts(raw,1.12)),"mastery":dict(gmast=pts(raw,1)/2)}
    out={}
    for k,g in G.items():
      P=dict(h.P,**g,tal=B[L],runs=40); s=[h.fight(L,'full',x,P) for x in range(40)]; out[k]=sum(v[0] for v in s)/40
    b=min(out.values()); print(L,tier," | ".join(f"{k} {b/v*100:.1f}%" for k,v in out.items()),flush=True)
