"""war_tiers.py LEVEL [RUNS]: Destroyer's talent options, one tier swapped from the best build, on one target (full) and on 4 (area build), as a share of the best build."""
import json,subprocess,sys,os
level=int(sys.argv[1]); runs=sys.argv[2] if len(sys.argv)>2 else "8"
B=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar"]
json.dump({"area":B[:6]+["whirlwar"]+[("jabp" if t=="jabxxwar" else t) for t in B[6:]]+[["slamxwar","has(sfreesla)"],"cleavwar"]},open("war_ti_rot.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); p['extra']="war_ti_rot.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
BEST={"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}
OPT={"15":["tquickxx","twidexxx"],"25":["tfightxx"],"45":["tsetupxx","trollxxx"],"55":["trestlxx","tendless"]}
tiers=[k for k in BEST if int(k)<=level]
sets=[("best",{k:BEST[k] for k in tiers})]+[(o,{**{k:BEST[k] for k in tiers},t:o}) for t in tiers for o in OPT[t] if t in os.environ.get('WARTI',"15,25,45,55").split(',')]+([("none"+t,{k:BEST[k] for k in tiers if k!=t}) for t in tiers if t in os.environ.get('WARNONE','').split(',')])
def run(tal,pk,rot):
    out=subprocess.run(["./war_pr",".",str(level),pk,"360",runs,"uncommon","5","0","brief",rot],env=dict(os.environ,TALENTS=json.dumps(tal),FOCUS="crit"),capture_output=True,text=True,check=True).stdout
    return [float(l.split()[1]) for l in out.splitlines() if "%" in l][0]
R={n:(run(t,"1","full"),run(t,"4","area")) for n,t in sets}
b=R["best"]
for n,(s,a) in R.items(): print(f"  {level} {n:9s} single {s/b[0]:.3f}  pack4 {a/b[1]:.3f}" + (f"  ({s:.1f}, {a:.1f})" if n=="best" else ""),flush=True)
