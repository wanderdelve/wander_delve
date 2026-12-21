"""war_ptaken.py LEVEL PACK [RUNS]: Protector prefixes of the greedy order on a pack: threat share and damage taken over full play's."""
import json,subprocess,sys,os
level,pack=sys.argv[1],sys.argv[2]; runs=sys.argv[3] if len(sys.argv)>3 else "16"
ORDER=os.environ.get('WARO',"hobblwar,gpounwar,sslamwar,blockwar,jabxxwar,disarwar,hitbkwar,chargwar,diginwar,wcryxwar").split(',')
FULL=["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"]
rots={f"g{i}":[t for t in FULL if t in ORDER[:i]] for i in range(1,len(ORDER))}
json.dump(rots,open("war_pt_rot.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); p["pextra"]="war_pt_rot.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
tal={k:v for k,v in {"15":"theavyxx","45":"taftersx"}.items() if int(k)<=int(level)}
env=dict(os.environ,TALENTS=json.dumps(tal),SPEC="protector",FOCUS="versatility")
out=subprocess.run(["./war_pr",".",level,pack,"360",runs,"uncommon","5","1","brief","full,"+",".join(rots)],env=env,capture_output=True,text=True,check=True).stdout
v={l.split()[0]:(float(l.split()[1]),float(l.split()[-1])) for l in out.splitlines() if "%" in l}
f=v["full"]
for i in range(1,len(ORDER)):
    g=v[f"g{i}"]; print(f"{i:2d} +{ORDER[i-1]:9s} threat {g[0]/f[0]*100:5.1f}%  taken x{g[1]/f[1]:.3f}")
print(f"full threat {f[0]:.1f} taken {f[1]:.5f}")
