"""mag_aoe.py PARAMS [overrides]: Forked Bolt against Fireball (each with Flame Jolt and Ice Spear), by pack size, in 60 s fights."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
D=os.environ.get("MAGDIR","mag")
ex={"sb":[["fjoltmag","target.refreshable(sburnmag)"],"fireball","ispearmg"],"ab":[["fjoltmag","target.refreshable(sburnmag)"],"forkmage","ispearmg"]}
json.dump(ex,open(D+"_ax.json","w")); subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":D+"_ax.json"})],check=True,env={**os.environ,"MAGDIR":D})
TAL={"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}
for l in [int(x) for x in os.environ.get("LV","20 40 60").split()]:
  out=[]
  for n in (1,2,3,4):
    o=subprocess.run(["./pr2",D,str(l),str(n),os.environ.get("SECS","60"),"10","uncommon","30","0","brief","sb,ab"],capture_output=True,text=True,env={**os.environ,"FOCUS":"versatility","SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=l})})
    d={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    out.append(f"{n}: {d['ab']/d['sb']:.2f}")
  print(l," ".join(out),flush=True)
