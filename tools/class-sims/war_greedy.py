"""war_greedy.py SPEC LEVEL [RUNS]: the curve pass's greedy build for one Warrior spec at one level, with ./war_pr.
Starts from the one ability closest to full play alone, then adds the one with the most gain per complexity."""
import json,subprocess,sys,os
spec,level=sys.argv[1],int(sys.argv[2]); runs=sys.argv[3] if len(sys.argv)>3 else "16"
PARAMS=os.environ.get('WARP','war_final.json')
PACK=os.environ.get('WARPACK','1')
LV=dict(cleavwar=4,whirlwar=30,slamxwar=1,jabxxwar=1,chargwar=2,swindwar=6,wreckwar=10,flankwar=10,finiswar=20,wcryxwar=20,spreewar=24,haymawar=40,serrawar=50,warpawar=60,
        sslamwar=10,hobblwar=10,blockwar=20,diginwar=24,disarwar=26,gpounwar=30,hitbkwar=46)
CX=dict(wcryxwar=2,swindwar=2,serrawar=2,spreewar=2,warpawar=2,finiswar=2,hitbkwar=2,diginwar=2)
if spec=="destroyer":
    FULL=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]
    TOK={"angry":"swindwar","warp":"warpawar","*":"finiswar","jabp":"jabxxwar"}
    tal={"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}; focus,fb,key="crit","0","extra"
    if PACK!="1":
        FULL=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","whirlwar","cleavwar","haymawar","jabp","wreckwar","flankwar","*","slamxwar"]
        tal={"15":"twidexxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}
else:
    FULL=["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"]
    TOK={}; tal={"15":"theavyxx","45":"taftersx"}; focus,fb,key="versatility","1","pextra"
tal={k:v for k,v in tal.items() if int(k)<=level}
ab=lambda t: TOK.get(t,t)
kit=[ab(t) for t in FULL if LV[ab(t)]<=level]
def run(sets):
    fs=lambda t,s: ["slamxwar","has(sfreesla)"] if PACK!="1" and t=="slamxwar" and "cleavwar" in s else t
    rots={f"g{i}":[fs(t,s) for t in FULL if ab(t) in s] for i,s in enumerate(sets)}
    json.dump(rots,open(f"war_g_{spec}.json","w"))
    p=json.load(open(PARAMS)); p[key]=f"war_g_{spec}.json"
    subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
    env=dict(os.environ,TALENTS=json.dumps(tal),SPEC=spec,FOCUS=focus)
    out=subprocess.run(["./war_pr",".",str(level),PACK,"360",runs,"uncommon","5",fb,"brief",",".join(rots)],env=env,capture_output=True,text=True,check=True).stdout
    v={l.split()[0]:float(l.split()[1]) for l in out.splitlines() if "%" in l}
    return [v[f"g{i}"] for i in range(len(sets))]
cur=[]; cx=0; curve=[]
while len(cur)<len(kit):
    cand=[a for a in kit if a not in cur]
    vals=run([cur+[a] for a in cand])
    base=curve[-1][2] if curve else 0
    if not cur: best=max(range(len(cand)),key=lambda i:vals[i])
    else: best=max(range(len(cand)),key=lambda i:(vals[i]-base)/CX.get(cand[i],1))
    cur.append(cand[best]); cx+=CX.get(cand[best],1); curve.append((cand[best],cx,vals[best]))
fullv=curve[-1][2]
for i,(a,c,v) in enumerate(curve): print(f"{i+1:2d} +{a:9s} cx {c:2d} {v/fullv*100:5.1f}%",flush=True)
