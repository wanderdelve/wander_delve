"""mag_bquest.py: Blood's solo damage (Bolt and Snap) at quest pace, with Elemental's Fireball unburned standing in for Bolt and Flame Jolt for Snap, no talents."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); D="md_bq"
json.dump({"solo":[sys.argv[2] if len(sys.argv)>2 else "fjoltmag","fireball"]},open(D+"_x.json","w"))
subprocess.run(["python3","gen_mage.py",json.dumps({**p,"fbburn":1,"extra":D+"_x.json"})],check=True,env={**os.environ,"MAGDIR":D})
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
out=[]
for L in T:
  b,m,kt=T[L]; best=0
  for f in ("","crit","haste","versatility"):
    o=subprocess.run(["./pr2",D,str(L),"1",str(kt/m),"60","uncommon","12","1","brief","solo"],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":"{}"})
    best=max(best,[float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x][0]/b/m)
  out.append(f"{L} {best:.2f}")
print(" | ".join(out))
