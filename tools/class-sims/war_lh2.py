"""war_lh.py PARAMS: full play against full play less one button, single target and pack of 4, at 20-60 (a loophole if dropping one gains)."""
import json,subprocess,sys,os
P=sys.argv[1]
ST=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]
PK=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","whirlwar","cleavwar","haymawar","jabxxwar","wreckwar","flankwar","*",["slamxwar","has(sfreesla)"]]
PK=[["jabxxwar",os.environ.get("JABC","rage < 20")] if t=="jabxxwar" else t for t in PK]
name=lambda t: t[0] if isinstance(t,list) else t
for l,pk,full,tal in [(l,pk,full,tal) for l in [int(x) for x in os.environ.get("LHL","20,30,40,50,60").split(",")] for pk,full,tal in (("1",ST,{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}),("4",PK,{"15":"twidexxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}))]:
    if pk not in os.environ.get("LHP","1,4"): continue
    rots={"full":full}
    for t in full: rots["no_"+name(t)]=[x for x in full if x is not t]
    json.dump(rots,open("war_lh_rot.json","w"))
    p=json.load(open(P)); p['extra']="war_lh_rot.json"; subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
    t={k:v for k,v in tal.items() if int(k)<=l}
    o=subprocess.run(["./war_pr",".",str(l),pk,"360","6","uncommon","5","0","brief",",".join(rots)],env=dict(os.environ,TALENTS=json.dumps(t),FOCUS="crit"),capture_output=True,text=True,check=True).stdout
    v={x.split()[0]:float(x.split()[1]) for x in o.splitlines() if "%" in x}
    worse=sorted(((v[k]/v["full"]-1)*100,k[3:]) for k in v if k!="full")[-2:]
    print(f"{l} pack {pk}: best drop "+", ".join(f"{k} {g:+.1f}%" for g,k in worse),flush=True)
