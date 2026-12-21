"""dru_mtest.py LEVEL: Mend's heal per use alone, with Bark Shield kept up, and with Green Growth kept up (engine check of Life's mastery)."""
import json,subprocess,os,sys
for k in ("main","low"):
    f=f"dru/{k}/rot/rotations/druid.json"; d=json.load(open(f))
    R={"m":["menddrux"],"bm":["barksdru","menddrux"],"gm":[["ggrowdru","!target.has(sggrowdr)"],"menddrux"]}
    d["rotations"]=[r for r in d["rotations"] if r["name"] not in R]+[{"name":n,"spec":"life","for":"healing","lists":{"main":[({"use":a[0],"if":a[1]} if isinstance(a,list) else {"use":a}) for a in l]}} for n,l in R.items()]
    json.dump(d,open(f,"w"),indent=1)
for foc in ("versatility","mastery"):
    o=subprocess.run(["./dru_hpr","dru",sys.argv[1],"1","90","4","uncommon","5","1","brief","m,bm,gm"],capture_output=True,text=True,env={**os.environ,"SPEC":"life","CLASS":"druid","FOCUS":foc,"BEFORE":"","TALENTS":"{}"})
    if o.returncode: print(o.stderr[-800:]); sys.exit(1)
    print(foc,[x for x in o.stdout.splitlines() if x.startswith(("heal menddrux","m ","bm","gm"))])
