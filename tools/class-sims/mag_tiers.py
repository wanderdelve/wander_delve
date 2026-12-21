"""mag_tiers.py PARAMS: Elemental's talent options per tier, full play, one big target (360 s) and a pack of 4 (60 s), best focus, as a share of the tier's best."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); D=os.environ.get("MAGDIR","mag")
subprocess.run(["python3","gen_mage.py",json.dumps(p)],check=True,env={**os.environ,"MAGDIR":D})
BASE={"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}
OPT={"15":["tbackfmg","tsecspmg","tkindlmg"],"45":["twildfmg","tbrokgmg","tlongqmg"],"55":["tstfrtmg","tqsentmg","tssentmg"]}
L={"15":20,"45":50,"55":60}
for t,opts in OPT.items():
  for pack,secs,rot in (("1","360","full"),("4","60","pack")):
    r={}
    for o in opts:
      tal={k:v for k,v in {**BASE,t:o}.items() if int(k)<=L[t]}; best=0
      for f in ("crit","haste","versatility"):
        x=subprocess.run(["./pr2",D,str(L[t]),pack,secs,"6","uncommon","30","0","brief",rot],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps(tal)})
        best=max(best,[float(y.split()[1]) for y in x.stdout.splitlines() if "%" in y][0])
      r[o]=best
    b=max(r.values()); print(t,"solo" if pack=="1" else "pack"," ".join(f"{k} {v/b*100:.0f}" for k,v in r.items()),flush=True)
