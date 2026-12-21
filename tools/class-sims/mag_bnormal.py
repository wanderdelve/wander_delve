"""mag_bnormal.py PARAMS [overrides-json]: Blood's falls a normal fight with the full kit, per mode and level."""
import bloodmodel as b, json, sys
b.P.update(json.load(open(sys.argv[1])))
if len(sys.argv)>2: b.P.update(json.loads(sys.argv[2]))
import os; N=int(os.environ.get("RUNS",60))
G=dict(vers=17.86); FT={"15":"bp","25":"fc","45":"rf","55":"so"}
for mode in ("","blanket","late"):
  out=[]
  for l in (10,20,30,40,50,60):
    kit={a for a in b.LEARN if b.LEARN[a]<=l}; b.ROT['sub']=kit
    s=[b.fight(l,'sub',x,dict(b.P,**G,tal=FT,mode=mode)) for x in range(N)]
    out.append(f"{l} {sum(v[1] for v in s)/N:.2f}/{sum(v[0] for v in s)/N:.2f}")
  print(mode or "expert",": "," | ".join(out),flush=True)
