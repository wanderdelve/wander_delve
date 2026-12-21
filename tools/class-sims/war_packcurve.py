"""war_packcurve.py LEVEL ORDER [PACK] [RUNS]: Destroyer's shares on a pack, each prefix of ORDER played with the pack rotation filtered to it, against all of it."""
import json,subprocess,sys,os
level,order=int(sys.argv[1]),sys.argv[2].split(','); pack=sys.argv[3] if len(sys.argv)>3 else "4"; runs=sys.argv[4] if len(sys.argv)>4 else "6"
AREA=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","whirlwar","wreckwar","flankwar","haymawar","*","jabxxwar",["cleavwar","rage >= 40"],"slamxwar"]
TOK={"angry":"swindwar","warp":"warpawar","*":"finiswar"}
ab=lambda t: TOK.get(t[0] if isinstance(t,list) else t,t[0] if isinstance(t,list) else t)
TAL={"15":"twidexxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}
tal={k:v for k,v in TAL.items() if int(k)<=level}
rots={f"p{i}":[t for t in AREA if ab(t) in order[:i]] for i in range(1,len(order)+1)}
json.dump(rots,open("war_g_destroyer.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); p['extra']="war_g_destroyer.json"
subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
env=dict(os.environ,TALENTS=json.dumps(tal),FOCUS="crit")
out=subprocess.run(["./war_pr",".",str(level),pack,"360",runs,"uncommon","5","0","brief",",".join(rots)],env=env,capture_output=True,text=True,check=True).stdout
v={l.split()[0]:float(l.split()[1]) for l in out.splitlines() if "%" in l}
top=v[f"p{len(order)}"]
print(f"destroyer {level} pack {pack}: "+", ".join(f"{i}:{order[i-1][:5]} {v[f'p{i}']/top*100:.0f}" for i in range(1,len(order)+1)))
