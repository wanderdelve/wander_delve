"""pal_tal.py SPEC LEVEL FOCUS PACK FB RUNS NAMES TALENTJSON...: each talent build's numbers against no talents."""
import json,subprocess,os,sys
spec,l,f,pack,fb,runs,names=sys.argv[1:8]
def run(t):
    o=subprocess.run(["./pr_pal","pal",l,pack,os.environ.get("SECS","360"),runs,os.environ.get("TIER","uncommon"),"5",fb,"brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":spec,"CLASS":"paladin","TALENTS":json.dumps(t)})
    if o.returncode: print(o.stderr[-600:]); sys.exit(1)
    r={}
    for x in o.stdout.splitlines():
        if "%" in x: w=x.split(); r[w[0]]=(float(w[1]),float(w[w.index("taken")+1]),float(w[w.index("heal")+1]))
    return r
base=run({})
print("base",{k:(round(v[0],1),round(v[1]*100,2)) for k,v in base.items()})
for t in sys.argv[8:]:
    r=run(json.loads(t))
    print(f"{t:60}",' '.join(f"{k} {r[k][0]/base[k][0]*100:.1f}% tk{r[k][1]/max(base[k][1],1e-9)*100:.0f} h{r[k][2]*100:.2f}" for k in r),flush=True)
