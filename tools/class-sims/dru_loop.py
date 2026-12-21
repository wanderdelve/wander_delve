"""dru_loop.py PARAMS LEVELS: loophole hunt, other rotations against full play on one target and on a pack of four."""
import json,subprocess,os,sys
from dru_pcurve import FULL_S,FULL_P,idof
base=json.load(open(sys.argv[1]))
drop=lambda F,*ids:[x for x in F if idof(x) not in ids]
sub=lambda F,a,b:[(b if idof(x)==a else x) for x in F]
V={"s_full":FULL_S,"s_notear":drop(FULL_S,"tearxdru"),"s_nobleed":drop(FULL_S,"bleeddru"),"s_spin":sub(FULL_S,"clawxdru","spinxdru"),
   "s_poolclaw":sub(FULL_S,"clawxdru",["clawxdru","energy > 80"]),"s_noscent":drop(FULL_S,"scentdru"),
   "s_bitefirst":[x for x in FULL_S if idof(x)!="bleeddru"][:-2]+[["bleeddru","points >= 5 && !target.has(sbleedru)"]]+[x for x in FULL_S if idof(x)!="bleeddru"][-2:],
   "s_nobite":drop(FULL_S,"bitexdru"),"s_teartop":[["tearxdru","target.refreshable(steardru) && points < 5"]]+drop(FULL_S,"tearxdru"),"p_full":FULL_P,"p_claw":sub(FULL_P,"spinxdru","clawxdru"),"p_tear":FULL_P[:-1]+[["tearxdru","target.refreshable(steardru) && points < 5"]]+FULL_P[-1:],"p_nobleed":drop(FULL_P,"bleeddru"),"p_nobite":drop(FULL_P,"bitexdru")}
json.dump(V,open("dru_loop_extra.json","w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_loop_extra.json"})],check=True)
TAL={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}
for L in sys.argv[2].split():
    for pack,pre in (("1","s_"),("4","p_")):
        o=subprocess.run([os.environ.get("PR","./pr2"),"dru",L,pack,"360","8","uncommon","5","0","brief",",".join(k for k in V if k.startswith(pre))],capture_output=True,text=True,
          env={**os.environ,"FOCUS":os.environ.get("FOCUS","haste"),"SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=int(L)})}).stdout
        r={x.split()[0]:float(x.split()[1]) for x in o.splitlines() if "%" in x}; f=r[pre+"full"]
        print(L,pack,", ".join(f"{k[2:]} {v/f*100:.0f}" for k,v in r.items() if k!=pre+"full"),flush=True)
