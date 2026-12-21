"""dru_fit.py PARAMS LEVEL 'SETS' [X]: shares of given ability sets (full list filtered) and full vs target."""
import json,subprocess,os,sys
from dru_curve_lib import FULL,idof,T
base=json.load(open(sys.argv[1])); L=int(sys.argv[2]); sets=json.loads(sys.argv[3])
if len(sys.argv)>4: base.update(json.loads(sys.argv[4]))
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
ex={f"s{i}":[x for x in FULL if idof(x) in S] for i,S in enumerate(sets)}
fn=f"dru_fit_{os.getpid()}.json"; json.dump(ex,open(fn,"w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":fn})],check=True)
o=subprocess.run(["./pr2","dru",str(L),"1","360",os.environ.get("RUNS","8"),"uncommon","5","0","brief","full,"+",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":os.environ.get("F","haste"),"SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L})})
os.remove(fn)
r={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
b,m,_=T[L]
print(f"{L} full {r['full']/b/m:.2f} | "+" | ".join(f"{'+'.join(a[:4] for a in S)} {r[f's{i}']/r['full']*100:.0f}" for i,S in enumerate(sets)),flush=True)
