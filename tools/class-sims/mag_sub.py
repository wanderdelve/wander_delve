"""mag_sub.py PARAMS OVERRIDE LEVEL SET;SET;...: shares of full play for given ability subsets."""
import sys,json,mag_greedy as g
g.p=json.load(open(sys.argv[1])); g.p.update(json.loads(sys.argv[2])); l=int(sys.argv[3])
sets=[x.split(",") for x in sys.argv[4].split(";")]
full,out=g.measure(l,sets)
print(l,sys.argv[2],f"full {full:.1f}"," | ".join(f"{'+'.join(s)} {o/full*100:.0f}" for s,o in zip(sets,out)))
