"""dru_cap.py: Fang's pack full play on 1, 4, 5 and 8 targets, with area hits uncapped, hard-capped as now, and soft-capped (linear stand-ins for the sqrt rule)."""
import json,subprocess,os
from dru_pcurve import FULL_P
base=json.load(open("fang_final_fix.json")); json.dump({"pk":FULL_P},open("dru_cap_extra.json","w"))
TAL={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}
for name,o in [("now (Spin uncapped, Red Moon 5)",{}),("softCap 6, about sqrt at 8",{"acap":6}),("softCap 5",{"acap":5})]:
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**o,"extra":"dru_cap_extra.json"})],check=True); row=[]
    for n in "1458":
        out=subprocess.run([os.environ.get("PR","./pr2"),"dru","60",n,"360","8","uncommon","5","0","brief","pk"],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps(TAL)}).stdout
        row.append(f"{n}: {[float(x.split()[1]) for x in out.splitlines() if '%' in x][0]:.0f}")
    print(name,"| "+"  ".join(row),flush=True)
