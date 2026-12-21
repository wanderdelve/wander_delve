"""war_wk.py PARAMS LEVEL COND: pack-4 full play with Wreck as is, Wreck only under COND, and no Wreck."""
import json,subprocess,sys,os
P,l,c=sys.argv[1],sys.argv[2],sys.argv[3]
PK=["wcryxwar",["swindwar","has(tangryxx) && rage < 30"],"serrawar","spreewar","chargwar","warpawar","whirlwar","cleavwar","haymawar","jabxxwar","wreckwar","flankwar","finiswar",["slamxwar","has(sfreesla)"]]
lv=dict(cleavwar=4,whirlwar=30,slamxwar=1,jabxxwar=1,chargwar=2,swindwar=6,wreckwar=10,flankwar=10,finiswar=20,wcryxwar=20,spreewar=24,haymawar=40,serrawar=50,warpawar=60)
nm=lambda t: t[0] if isinstance(t,list) else t
PK=[t for t in PK if lv[nm(t)]<=int(l)]
rots={"full":PK,"cond":[["wreckwar",c] if t=="wreckwar" else t for t in PK],"nowreck":[t for t in PK if t!="wreckwar"]}
json.dump(rots,open("war_wk_rot.json","w"))
p=json.load(open(P)); p['extra']="war_wk_rot.json"; subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
tal={k:v for k,v in {"15":"twidexxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}.items() if int(k)<=int(l)}
o=subprocess.run(["./war_pr",".",l,"4","360","8","uncommon","5","0","brief","full,cond,nowreck"],env=dict(os.environ,TALENTS=json.dumps(tal),FOCUS="crit"),capture_output=True,text=True,check=True).stdout
print(l,c,o.strip().replace("\n"," | "))
