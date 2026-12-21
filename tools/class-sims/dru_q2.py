"""dru_q2.py OVERRIDES [levels]: quest pace with the reduced rotation minus 2-minute cooldowns (Lunge opener, Blood Scent, Bleed Out, Tear, Bite, Claw), and long-fight full vs target."""
import json,subprocess,os,sys
from dru_pcurve import FULL_S,idof
from dru_curve_lib import T
base=json.load(open(os.environ.get("FP","fang_final_fix.json"))); base.update(json.loads(sys.argv[1]))
cd={"redmndru","packxdru","frenzdru","drinkdru"}
fn=f"dru_q2_{os.getpid()}.json"; json.dump({"solo":[x for x in FULL_S if idof(x) not in cd]},open(fn,"w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":fn})],check=True)
TAL={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}
for L in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    b,m,kt=T[L]; tal=json.dumps({k:v for k,v in TAL.items() if int(k)<=L}); env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","TALENTS":tal}
    q=subprocess.run(["./pr2","dru",str(L),"1",str(kt/m),"60","uncommon","12","1","brief","solo"],capture_output=True,text=True,env={**env,"BEFORE":"poolxdru,stealth"}).stdout
    f=subprocess.run(["./pr2","dru",str(L),"1","360","6","uncommon","5","0","brief","full"],capture_output=True,text=True,env={**env,"BEFORE":"poolxdru"}).stdout
    g=lambda o:[float(x.split()[1]) for x in o.splitlines() if "%" in x][0]
    print(L,f"quest {g(q)/b/m:.2f}  long {g(f)/b/m:.2f}",flush=True)
os.remove(fn)
