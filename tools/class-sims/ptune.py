"""ptune.py PARAMS [override]: Protector at each level: best full damage against the base line, lean and
reduced shares of threat, damage taken against Destroyer's in the same gear, and lean's taken against full's."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
F=["","crit","haste","versatility"]
LV=[int(x) for x in os.environ.get("LV","10 15 20 30 40 50 60").split()]
def run(spec,l,f,names,runs=8):
    o=subprocess.run(["./pr",".",str(l),"1","360",str(runs),os.environ.get("TIER","uncommon"),"5","1","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":spec})
    r={}
    for x in o.stdout.splitlines():
        if "%" in x: w=x.split(); r[w[0]]=(float(w[1]),float(w[-1]))
        if x.startswith("base"): r["base"]=float(x.split()[-1])
    return r
for l in LV:
    best=None
    for f in F:
        r=run("protector",l,f,"full,lean,trim")
        if not best or r["full"][0]>best[1]["full"][0]: best=(f or "even",r)
    f,r=best; d=run("destroyer",l,"" if f=="even" else f,"full",4)
    print(f"{l}: full {r['full'][0]/r['base']:.2f} of base ({f}) | lean {r['lean'][0]/r['full'][0]*100:.0f}% trim {r['trim'][0]/r['full'][0]*100:.0f}% | taken vs destroyer {r['full'][1]/d['full'][1]:.2f} | lean taken x{r['lean'][1]/r['full'][1]:.2f} trim x{r['trim'][1]/r['full'][1]:.2f}",flush=True)
