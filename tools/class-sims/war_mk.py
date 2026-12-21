"""war_mk.py OUT DELTA_JSON: war_final.json plus a delta; "curvex" scales Destroyer's curve, "pmulx" Protector's."""
import json,sys
d=json.load(open('war_final.json')); x=json.loads(sys.argv[2])
cx=x.pop('curvex',None); px=x.pop('pmulx',None); d.update(x)
if cx: d['curve']=[[l,round(m*(cx[str(l)] if isinstance(cx,dict) else cx),4)] for l,m in d['curve']]
if px: d['pmul']=[[l,round(m*(px[str(l)] if isinstance(px,dict) else px),4)] for l,m in d['pmul']]
json.dump(d,open(sys.argv[1],'w'))
