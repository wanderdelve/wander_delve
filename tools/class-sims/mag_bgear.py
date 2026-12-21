"""mag_bgear.py PARAMS LEVEL [talents json]: Blood's full-play mana a minute in each gear lean, quest and far better."""
import bloodmodel as b, json, sys
b.P.update(json.load(open(sys.argv[1]))); lv=int(sys.argv[2])
if len(sys.argv)>3: b.P['tal']=json.loads(sys.argv[3])
# Stat prices, the user's decision 2026-12-18: versatility costs 12% more rating a point, haste 6% less.
G={"quest":{"even":dict(crit=10,haste=10.64),"crit":dict(crit=20),"haste":dict(haste=21.28),"versatility":dict(vers=17.86),"mastery":dict(mast=20)},
   "epic+100":{"even":dict(crit=20,haste=21.28),"crit":dict(crit=39),"haste":dict(haste=40.9),"versatility":dict(vers=35.1),"mastery":dict(mast=39)}}
for tier,g in G.items():
    out={}
    for k,v in g.items():
        P=dict(b.P,**{**dict(crit=0,haste=0,vers=0,mast=0),**v},runs=40); o=b.measure(lv,P)
        out[k]=(o['full'][0],o['full'][1],o['full'][0]/o['lean'][0],o['full'][0]/o['trim'][0])
    best=min(out,key=lambda k:out[k][0])
    print(tier,"best",best,"|"," ".join(f"{k} {out[best][0]/v[0]*100:.0f}% (falls {v[1]:.2f}, lean {v[2]*100:.0f}% trim {v[3]*100:.0f}%)" for k,v in out.items()))
