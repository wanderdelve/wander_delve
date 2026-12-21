"""dru_spin.py PARAMS-JSON-OVERRIDES LEVELS: full play with Claw as builder vs Ripping Spin as builder, on 1-4 targets; ratio spin/claw."""
import json,subprocess,os,sys
from dru_pcurve import FULL,idof
base=json.load(open(os.environ.get("FP","fang_final_curve.json"))); base.update(json.loads(sys.argv[1]))
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
ex={"claw":[x for x in FULL if idof(x)!="spinxdru"],"spin":([x for x in FULL if idof(x) not in ("clawxdru","tearxdru")] if os.environ.get("SPINNOTEAR") else [x for x in FULL if idof(x)!="clawxdru"])}
json.dump(ex,open("dru_spin_extra.json","w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_spin_extra.json"})],check=True)
for L in sys.argv[2].split():
    row=[]
    for pack in "1234":
        o=subprocess.run([os.environ.get("PR","./pr2"),"dru",L,pack,"360",os.environ.get("RUNS","6"),"uncommon","5","0","brief","claw,spin"],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=int(L)})})
        r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
        row.append(f"{pack}: {r['claw']:.0f}/{r['spin']:.0f}={r['spin']/r['claw']:.2f}")
    print(L,"  ".join(row),flush=True)
