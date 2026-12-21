"""war_greedy.py SPEC LEVEL [RUNS]: the curve pass's greedy build for one Warrior spec at one level, with ./war_pr.
Starts from the one ability closest to full play alone, then adds the one with the most gain per complexity."""
import json,subprocess,sys,os
spec,level=sys.argv[1],int(sys.argv[2]); runs=sys.argv[3] if len(sys.argv)>3 else "16"
PARAMS=os.environ.get('WARP','war_final.json')
LV=dict(slamxwar=1,jabxxwar=1,chargwar=2,swindwar=6,wreckwar=10,flankwar=10,finiswar=20,wcryxwar=20,spreewar=24,haymawar=40,serrawar=50,warpawar=60,
        sslamwar=10,hobblwar=10,blockwar=20,diginwar=24,disarwar=26,gpounwar=30,hitbkwar=46)
CX=dict(wcryxwar=2,swindwar=2,serrawar=2,spreewar=2,warpawar=2,finiswar=2,hitbkwar=2,diginwar=2)
if spec=="destroyer":
    FULL=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]
    TOK={"angry":"swindwar","warp":"warpawar","*":"finiswar"}
    tal={"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}; focus,fb,key="crit","0","extra"
else:
    FULL=["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"]
    TOK={}; tal={"15":"theavyxx","45":"taftersx"}; focus,fb,key="versatility","1","pextra"
tal={k:v for k,v in tal.items() if int(k)<=level}
ab=lambda t: TOK.get(t,t)
kit=[ab(t) for t in FULL if LV[ab(t)]<=level]
def run(sets):
    rots={f"g{i}":([t for t in FULL if ab(t) in s] or [["jabxxwar","rage > 500"]]) for i,s in enumerate(sets)}
    json.dump(rots,open(f"war_g_{spec}.json","w"))
    p=json.load(open(PARAMS)); p[key]=f"war_g_{spec}.json"
    subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
    env=dict(os.environ,TALENTS=json.dumps(tal),SPEC=spec,FOCUS=focus)
    out=subprocess.run(["./war_pr",".",str(level),"1","360",runs,"uncommon","5",fb,"brief","full,"+",".join(rots)],env=env,capture_output=True,text=True,check=True).stdout
    v={l.split()[0]:(float(l.split()[1]),float(l.split()[-1])) for l in out.splitlines() if "%" in l}
    return v["full"],[v[f"g{i}"] for i in range(len(sets))]
# Score: threat share plus, for a tank, damage taken as a share (full play's taken over the subset's), in points.
tank=spec=="protector"
cur=[]; cx=0; prev=None
while len(cur)<len(kit):
    cand=[a for a in kit if a not in cur]
    full,vals=run([cur+[a] for a in cand]+([cur] if cur else [[]]))
    th=lambda x: x[0]/full[0]*100; tk=lambda x: full[1]/x[1]*100 if x[1] else 100
    score=lambda x: th(x)+(tk(x) if tank else 0)
    now=vals[-1]
    if not cur: best=max(range(len(cand)),key=lambda i:score(vals[i]))
    else: best=max(range(len(cand)),key=lambda i:(score(vals[i])-score(now))/CX.get(cand[i],1))
    cur.append(cand[best]); cx+=CX.get(cand[best],1); b=vals[best]
    print(f"{len(cur):2d} +{cand[best]:9s} cx {cx:2d} threat {th(b):5.1f}%"+(f"  taken score {tk(b):5.1f}%" if tank else ""),flush=True)
