"""dru_gear.py: Fang full play at 60 on one target, each gear focus, in quest gear and far better gear, against haste."""
import json,subprocess,os
base=json.load(open(os.environ.get("FP","druid_final8.json")))
subprocess.run(["python3","gen_dru.py",json.dumps(base)],check=True)
for tier in ("uncommon","epic+100"):
    r={}
    for f in ("haste","crit","versatility","mastery","crit,haste"):
        o=subprocess.run([os.environ.get("PR","./pr3"),"dru",os.environ.get("LV","60"),"1","360","16",tier,"5","0","brief","full"],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'}).stdout
        r[f]=float([x for x in o.splitlines() if x.startswith("full ")][0].split()[1])
    b=max(r.values()); print(tier,", ".join(f"{k} {v/b*100:.1f}" for k,v in r.items()),flush=True)
