"""mag_bsac.py PARAMS: expert Blood's mana a minute (normal fight, full kit) for Sacrifice thresholds."""
import bloodmodel as b, json, sys
b.P.update(json.load(open(sys.argv[1]))); G=dict(vers=17.86); FT={"15":"bp","25":"fc","45":"rf","55":"so"}
for xf in (.6,.7,.75):
  for xr in (.5,.6,.7):
    if xf==0 and xr>.7: continue
    out=[]
    for l in (20,40,60):
      b.ROT['sub']={a for a in b.LEARN if b.LEARN[a]<=l}
      s=[b.fight(l,'sub',x,dict(b.P,**G,tal=FT,xsacfull=xf,xsacfree=xr)) for x in range(40)]
      out.append(f"{sum(v[0] for v in s)/40:.2f}/{sum(v[1] for v in s)/40:.2f}")
    print(xf,xr," ".join(out),flush=True)
