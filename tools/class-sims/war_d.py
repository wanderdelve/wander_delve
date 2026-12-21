"""war_d.py BASE OUT DELTA_JSON: BASE plus a delta (curves merged), written to OUT."""
import json,sys
d=json.load(open(sys.argv[1])); x=json.loads(sys.argv[3])
c=x.pop('curves',None); d.update(x)
if c: d.setdefault('curves',{}).update(c)
json.dump(d,open(sys.argv[2],'w'))
