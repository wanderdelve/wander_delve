"""war_area.py LEVEL [RUNS]: Destroyer on 1-4 targets: Slam, Cleaving Slash in Slam's place, and each with Whirling Slash, as a share of the Slam build on the same pack."""
import json,subprocess,sys,os
level=sys.argv[1]; runs=sys.argv[2] if len(sys.argv)>2 else "8"
B=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar"]
W=B[:6]+["whirlwar"]+B[6:]
rots={"st":B+["slamxwar"],"cl":B+["cleavwar"],"wh":W+["slamxwar"],"whcl":W+["cleavwar"]}
json.dump(rots,open("war_ar_rot.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); p['extra']="war_ar_rot.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
tal=json.loads(os.environ.get('WART','{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}'))
tal={k:v for k,v in tal.items() if int(k)<=int(level)}
env=dict(os.environ,TALENTS=json.dumps(tal),FOCUS="crit")
for pk in (os.environ.get('WARPK','1,2,3,4')).split(','):
    out=subprocess.run(["./war_pr",".",level,pk,"360",runs,"uncommon","5","0","brief",",".join(rots)],env=env,capture_output=True,text=True,check=True).stdout
    v={l.split()[0]:float(l.split()[1]) for l in out.splitlines() if "%" in l}
    print(f"{level} pack {pk}: "+"  ".join(f"{k} {v[k]/v['st']:.2f}" for k in rots)+f"  (st {v['st']:.0f})",flush=True)
