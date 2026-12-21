"""war_cdlean.py LEVEL [RUNS]: what each Destroyer cooldown adds, on one target (Slam build) and on a pack of 4 (area build)."""
import json,subprocess,sys,os
level=sys.argv[1]; runs=sys.argv[2] if len(sys.argv)>2 else "8"
B=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar"]
ST=B+["slamxwar"]; AR=B[:6]+["whirlwar"]+B[6:]+["cleavwar"]
CD={"wcryxwar":"War Cry","serrawar":"Serrated","spreewar":"Spree","warp":"Warpath"}
rots={"st":ST,"ar":AR}
for c in CD: rots["st_"+c]=[a for a in ST if a!=c]; rots["ar_"+c]=[a for a in AR if a!=c]
json.dump(rots,open("war_cd_rot.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); p['extra']="war_cd_rot.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
tal=json.loads(os.environ.get('WART','{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}'))
env=dict(os.environ,TALENTS=json.dumps(tal),FOCUS="crit")
V={}
for pk,pre in (("1","st"),("4","ar")):
    names=[k for k in rots if k.startswith(pre)]
    out=subprocess.run(["./war_pr",".",level,pk,"360",runs,"uncommon","5","0","brief",",".join(names)],env=env,capture_output=True,text=True,check=True).stdout
    V.update({l.split()[0]:float(l.split()[1]) for l in out.splitlines() if "%" in l})
for c,n in CD.items(): print(f"  {n:9s} single +{(V['st']/V['st_'+c]-1)*100:4.1f}%  pack +{(V['ar']/V['ar_'+c]-1)*100:4.1f}%")
