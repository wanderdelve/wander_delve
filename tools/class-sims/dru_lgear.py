import healmodel as h,json,sys
h.P.update(json.load(open('life_final2.json')))
L=int(sys.argv[1]) if len(sys.argv)>1 else 60
for tier,e,f in (("quest",10,20),("epic+100",20.9,40.4)):
  G={"even":dict(gcrit=e,ghaste=e),"crit":dict(gcrit=f),"haste":dict(ghaste=f),"versatility":dict(gvers=f),"mastery":dict(gmast=f/2)}
  out={}
  for k,g in G.items():
    P=dict(h.P,**g,runs=40); s=[h.fight(L,'full',x,P) for x in range(40)]
    out[k]=(sum(v[0] for v in s)/40,sum(v[1] for v in s)/40)
  b=min(v[0] for v in out.values())
  print(tier," | ".join(f"{k} {b/v[0]*100:.0f}% f{v[1]:.2f}" for k,v in out.items()))
