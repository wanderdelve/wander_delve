"""pal_dchk.py PARAMS: Defender at each level: full threat against the base line (best of crit and versatility), lean share, and taken."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); subprocess.run(["python3","gen_pal.py",json.dumps(p)],check=True)
LV=[int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]
for l in LV:
    best=None
    for f in ["crit","versatility"]:
        o=subprocess.run([os.environ.get("PR","./pr2"),os.environ.get("PALDIR","pal"),str(l),"1","360","8","uncommon","5","1","brief","full,lean"],capture_output=True,text=True,env={"TALENTS":json.dumps({k:v for k,v in json.loads(os.environ.get("TAL",'{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}')).items() if int(k)<=l}),**os.environ,"FOCUS":f,"SPEC":"defender","CLASS":"paladin"})
        r={x.split()[0]:(float(x.split()[1]),float(x.split()[-1])) for x in o.stdout.splitlines() if "%" in x}
        base=[float(x.split()[-1]) for x in o.stdout.splitlines() if x.startswith("base")][0]
        if not best or r["full"][0]>best[1]["full"][0]: best=(f,r,base)
    f,r,b=best
    print(f"{l}: full {r['full'][0]/b:.2f} of base ({f}) | lean {r['lean'][0]/r['full'][0]*100:.0f}% | taken {r['full'][1]:.4f} lean x{r['lean'][1]/r['full'][1]:.2f}",flush=True)
