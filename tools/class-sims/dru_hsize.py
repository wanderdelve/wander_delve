"""dru_hsize.py PARAMS [levels]: on the shipped record, what each of Life's direct heals heals per cast, as a share of
a same-level tank's health (1.1 times Life's own in typical gear, the balance doc's tank), against the heal model's sizes."""
import json,subprocess,os,sys
base=json.load(open(sys.argv[1]))
subprocess.run(["python3","gen_dru.py",json.dumps(base)],check=True,env={**os.environ,"SHIP":"1"})
R={"dm":["dmenddru"],"md":["menddrux"],"fl":["fleafdru"],"hv":["harvsdru","ggrowdru"]}
for k in ("main","low"):
    f=f"dru/{k}/rot/rotations/druid.json"; d=json.load(open(f))
    d["rotations"]+=[{"name":n,"spec":"life","for":"healing","lists":{"main":[{"use":a} for a in l]}} for n,l in R.items()]
    json.dump(d,open(f,"w"),indent=1)
WANT={"dmenddru":lambda L:.40 if L>=20 else .30,"menddrux":lambda L:.20,"fleafdru":lambda L:.20,"harvsdru":lambda L:None}
for L in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split():
    o=subprocess.run(["./dru_hpr","dru",L,"1","90","4","uncommon","5","1","brief",",".join(R)],capture_output=True,text=True,env={**os.environ,"SPEC":"life","CLASS":"druid","FOCUS":"versatility","BEFORE":"","TALENTS":"{}"})
    if o.returncode: print(o.stderr[-800:]); sys.exit(1)
    for x in o.stdout.splitlines():
        if x.startswith("heal "):
            p=x.split(); a=p[1]; v=float(p[2]); mh=float(p[-1]); share=v/(1.1*mh)
            w=WANT.get(a,lambda L:None)(int(L))
            print(L,a,f"{share*100:.1f}% of a tank" + (f" (model {w*100:.0f}%)" if w else ""),flush=True)
