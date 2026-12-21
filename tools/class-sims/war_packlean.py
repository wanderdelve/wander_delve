"""war_packlean.py PARAMS: lean play on a pack of 4 against full play there. Lean is the single-target lean set (where the single-target curve passes 2/3),
played alone and with Cleaving Slash added, in the pack build's order with the pack talents."""
import json,subprocess,sys,os
P=sys.argv[1]
LEAN={10:["wreckwar","jabxxwar"],20:["wreckwar","flankwar"],30:["wreckwar","flankwar","slamxwar"],40:["wreckwar","haymawar","flankwar"],
      50:["wreckwar","haymawar","flankwar","finiswar"],60:["wreckwar","haymawar","flankwar","finiswar"]}
TOK={"angry":"swindwar","warp":"warpawar","*":"finiswar","jabp":"jabxxwar"}
FULL=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","whirlwar","cleavwar","haymawar","jabp","wreckwar","flankwar","*","slamxwar"]
LV=dict(cleavwar=4,whirlwar=30,slamxwar=1,jabxxwar=1,chargwar=2,swindwar=6,wreckwar=10,flankwar=10,finiswar=20,wcryxwar=20,spreewar=24,haymawar=40,serrawar=50,warpawar=60)
for l,lean in LEAN.items():
    ab=lambda t: TOK.get(t,t)
    kit=[ab(t) for t in FULL if LV[ab(t)]<=l]
    fs=lambda t,s: ["slamxwar","has(sfreesla)"] if t=="slamxwar" and "cleavwar" in s else t
    sets={"full":kit,"lean":lean,"leancl":lean+["cleavwar"]}
    rots={k:[fs(t,s) for t in FULL if ab(t) in s] for k,s in sets.items()}
    json.dump(rots,open("war_pl_rot.json","w"))
    p=json.load(open(P)); p['extra']="war_pl_rot.json"; subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
    tal={k:v for k,v in {"15":"twidexxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}.items() if int(k)<=l}
    o=subprocess.run(["./war_pr",".",str(l),"4","360","6","uncommon","5","0","brief","full,lean,leancl"],env=dict(os.environ,TALENTS=json.dumps(tal),FOCUS="crit"),capture_output=True,text=True,check=True).stdout
    v={x.split()[0]:float(x.split()[1]) for x in o.splitlines() if "%" in x}
    print(f"{l}: lean {v['lean']/v['full']*100:.0f}%, lean with Cleaving Slash {v['leancl']/v['full']*100:.0f}%",flush=True)
