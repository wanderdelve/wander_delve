"""pal_rescale.py IN OUT [override] : rescale the class curve so Avenger's long fight (crit, best talents) is 1.00 at each level, Defender ranks compensated. Two passes."""
import json,subprocess,os,sys
os.environ.setdefault("PALDIR","pal_s")
p=json.load(open(sys.argv[1]))
if len(sys.argv)>3: p.update(json.loads(sys.argv[3]))
T={10:(14.7,1.1),20:(27,1.2),30:(50.5,1.25),40:(76.6,1.3),50:(106,1.35),60:(139.4,1.4)}
TA={"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}
LV=[int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]
for it in range(int(os.environ.get("PASSES","2"))):
    subprocess.run(["python3","gen_pal.py",json.dumps(p)],check=True)
    L={}
    for l in LV:
        o=subprocess.run(["./pr_pal2",os.environ["PALDIR"],str(l),"1","360","6","uncommon","5","0","brief","full"],capture_output=True,text=True,env={**os.environ,"FOCUS":"crit","SPEC":"avenger","CLASS":"paladin","TALENTS":json.dumps({k:v for k,v in TA.items() if int(k)<=l})})
        L[l]=float([x for x in o.stdout.splitlines() if "%" in x][0].split()[1])/T[l][0]/T[l][1]
    print("pass",it," ".join(f"{l}:{v:.3f}" for l,v in L.items()),flush=True)
    f={l:(1/v)**1.4 for l,v in L.items()}
    p["curve"]=[[l,round(c*f.get(l,1),4)] for l,c in p["curve"]]
    p["dranks"]=[[l,round(c/f.get(l,1),4)] for l,c in p["dranks"]]
json.dump(p,open(sys.argv[2],"w"))
