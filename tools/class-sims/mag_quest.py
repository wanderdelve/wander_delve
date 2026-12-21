"""mag_quest.py PARAMS LEVELS: Elemental's quest pace (solo rotation, short fight, full mana), best of focuses and talent sets, as a share of the target."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
SETS={"bf":{"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"},"ss":{"15":"tsecspmg","45":"twildfmg","55":"tqsentmg"},"kq":{"15":"tkindlmg","45":"tlongqmg","55":"tssentmg"}}
F=["","crit","haste","versatility"]
subprocess.run(["python3","gen_mage.py",json.dumps(p)],check=True)
out=[]
for L in [int(x) for x in sys.argv[2].split()]:
  b,m,kt=T[L]; best=(0,"")
  for s,tal in SETS.items():
    for f in F:
      o=subprocess.run(["./pr2",os.environ.get("MAGDIR","mag"),str(L),"1",str(kt/m),"60","uncommon","12","1","brief","solo"],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps({k:v for k,v in tal.items() if int(k)<=L})})
      v=[float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x][0]/b/m
      best=max(best,(v,f"{s},{f or 'even'}"))
  out.append(f"{L} {best[0]:.2f} ({best[1]})")
print(" | ".join(out),flush=True)
