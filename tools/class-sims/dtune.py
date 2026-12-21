"""dtune.py PARAMS [override]: Defender at each level: long-fight full against the base line, lean and reduced
threat shares, damage taken against Avenger's in the same gear, lean's taken against full's, and quest pace."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
subprocess.run(["python3","gen_pal.py",json.dumps(p)],check=True)
F=["","crit","haste","versatility"]
T={10:(14.7,13.5),15:(20.8,15.75),20:(27,17.9),30:(50.5,18.9),40:(76.6,19.9),50:(106,20.9),60:(139.4,21.9)}
LV=[int(x) for x in os.environ.get("LV","10 15 20 30 40 50 60").split()]
def run(spec,l,f,names,secs=360,runs=6,fb=1):
    o=subprocess.run(["./pr","pal",str(l),"1",str(secs),str(runs),"uncommon","5",str(fb),"brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":spec,"CLASS":"paladin"})
    if o.returncode: print(o.stderr[-400:]); sys.exit(1)
    return {x.split()[0]:(float(x.split()[1]),float(x.split()[-1])) for x in o.stdout.splitlines() if "%" in x}
for l in LV:
    base,kt=T[l]; best=None
    for f in F:
        r=run("defender",l,f,"full,lean,trim")
        if not best or r["full"][0]>best[1]["full"][0]: best=(f or "even",r)
    f,r=best; a=run("avenger",l,"" if f=="even" else f,"full",runs=4)
    q=max(run("defender",l,x,"solo",kt,60)["solo"][0] for x in F)
    print(f"{l}: full {r['full'][0]/base:.2f} of base ({f}) | lean {r['lean'][0]/r['full'][0]*100:.0f}% trim {r['trim'][0]/r['full'][0]*100:.0f}% | taken vs avenger {r['full'][1]/a['full'][1]:.2f} | lean taken x{r['lean'][1]/r['full'][1]:.2f} trim x{r['trim'][1]/r['full'][1]:.2f} | quest {q/base:.2f}",flush=True)
