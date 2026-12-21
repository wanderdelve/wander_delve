"""dru_pool.py PARAMS LEVELS: full play on one target with and without energy pooling for Claw."""
import json,subprocess,os,sys
from dru_pcurve import FULL_S,idof
base=json.load(open(sys.argv[1]))
sub=lambda F,a,b:[(b if idof(x)==a else x) for x in F]
V={"full":FULL_S,"pool80":sub(FULL_S,"clawxdru",["clawxdru","energy > 80"]),"pool80f":sub(FULL_S,"clawxdru",["clawxdru","energy > 80 || has(sfrenzdr)"])}
json.dump(V,open("dru_pool_extra.json","w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_pool_extra.json"})],check=True)
TAL={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}
for L in sys.argv[2].split():
    o=subprocess.run([os.environ.get("PR","./pr2"),"dru",L,"1","360","10","uncommon","5","0","brief",",".join(V)],capture_output=True,text=True,
      env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=int(L)})}).stdout
    r={x.split()[0]:float(x.split()[1]) for x in o.splitlines() if "%" in x}
    print(L,", ".join(f"{k} {v/r['full']*100:.1f}" for k,v in r.items() if k!="full"),flush=True)
