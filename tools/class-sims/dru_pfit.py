"""dru_pfit.py OVERRIDES LEVEL PACK ORDER: cumulative shares of ORDER's prefixes (auto first) against full play with spin, and full vs target."""
import json,subprocess,os,sys
from dru_pcurve import fullfor,idof,NEVER
from dru_curve_lib import T
base=json.load(open(os.environ.get("FP","fang_final_curve.json"))); base.update(json.loads(sys.argv[1]))
L,pack,order=int(sys.argv[2]),sys.argv[3],sys.argv[4].split(",")
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
FULL=fullfor(pack); ex={"all":FULL,"p0":NEVER}
for i in range(1,len(order)+1): ex[f"p{i}"]=[x for x in FULL if idof(x)[:5] in order[:i]]
fn=f"dru_pfit_{os.getpid()}.json"; json.dump(ex,open(fn,"w"))
gen=f"dru_pfit_gen_{os.getpid()}"
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":fn})],check=True)
o=subprocess.run(["./pr2","dru",str(L),pack,"360",os.environ.get("RUNS","6"),"uncommon","5","0","brief",",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L})})
os.remove(fn)
if o.returncode: print(o.stderr[-400:]); sys.exit(1)
r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
b,m,_=T[L]; a=r["all"]
print(f"{L} p{pack} full {a/b/m:.2f}: auto {r['p0']/a*100:.0f} "+" ".join(f"{order[i-1]} {r[f'p{i}']/a*100:.0f}" for i in range(1,len(order)+1)),flush=True)
