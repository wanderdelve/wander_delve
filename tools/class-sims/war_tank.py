"""war_tank.py LEVEL ORDER [RUNS] [PACK]: Protector in a group with two Destroyers (full play) on a pack, one run per prefix of ORDER.
Taunt is always named (never pressed by the list itself), so the tank bot taunts loose mobs back. Reports per prefix:
threat losses a fight, seconds a mob spends off the tank a fight, the tank's damage taken and its damage done."""
import json,subprocess,sys,os,statistics as st
level,order=int(sys.argv[1]),sys.argv[2].split(','); runs=sys.argv[3] if len(sys.argv)>3 else "40"; pack=int(sys.argv[4]) if len(sys.argv)>4 else 3
PF=["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"]
DF=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","finiswar","jabxxwar","slamxwar"]
u=lambda a,c=None: {"use":a,"if":c} if c else {"use":a}
def plist(s):
    L=[u("tauntwar","rage > 500")]
    for a in PF:
        if a not in s: continue
        if a=="chargwar":
            if os.environ.get("WTCHG","time < 1")!="drop": L.append(u(a,os.environ.get("WTCHG","time < 1")))
        elif a=="sslamwar": L+=[u("cleavwar","enemies(10) >= 2"),u(a)]
        else: L.append(u(a))
    return L
def dlist():
    L=[]
    for a in DF:
        if a=="angry": L.append(u("swindwar","has(tangryxx) && rage < 70"))
        elif a=="warp": L.append(u("warpawar","cooldown(wreckwar) > 4"))
        elif a=="chargwar":
            if os.environ.get("WTCHG","time < 1")!="drop": L.append(u(a,os.environ.get("WTCHG","time < 1")))
        else: L.append(u(a))
    return L
rots=[{"name":f"t{i}","spec":"protector","for":"tanking","lists":{"main":plist(order[:i])}} for i in range(1,len(order)+1)]
rots.append({"name":"dfull","spec":"destroyer","for":"damage","lists":{"main":dlist()}})
json.dump({"class":"stock-system:warrior","rotations":rots,"focuses":[{"name":"vers","weights":{"versatilityRating":1}},{"name":"crit","weights":{"critRating":1}}]},open("war_tankrot.json","w"))
p=json.load(open(os.environ.get('WARP','war_final.json'))); subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
TP={k:v for k,v in {"15":"theavyxx","45":"taftersx"}.items() if int(k)<=level}
TD={k:v for k,v in {"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}.items() if int(k)<=level}
here=os.getcwd()
for i in ([len(order)] if os.environ.get("WTLAST") else range(1,len(order)+1)):
    cfg={"world":"pk/fixture-world","class":"stock-system:warrior","level":level,"specialization":"protector","talents":TP,
         "typical":{"quality":"uncommon","focus":{"versatilityRating":1}},"creature":"gobl0001","creatureLevel":level,"distance":float(os.environ.get("WTDIST","20")),"arena":200,
         "layout":{"kind":"camp","count":pack,"spacing":8},"role":"tank","targeting":"focus","limit":300,"sloppiness":"perfect",
         "bot":{"rotation":f"t{i}","rotations":f"{here}/war_tankrot.json"},
         "group":[{"class":"stock-system:warrior","level":level,"specialization":"destroyer","talents":TD,"role":"damage","sloppiness":"perfect",
                   "typical":{"quality":"uncommon","focus":{"critRating":1}},"bot":{"rotation":"dfull","rotations":f"{here}/war_tankrot.json","threat_wait":float(os.environ.get("WAIT","1.5"))}} for _ in range(2)]}
    json.dump(cfg,open("war_tankcfg.json","w"))
    out=subprocess.run(["war_target/release/wanderdelve-botsim","--runs",runs,"--json","war_tankcfg.json"],env=dict(os.environ,DELVE_PACKAGES=f"{here}/pk"),capture_output=True,text=True)
    if out.returncode: print(out.stderr[-2000:]); sys.exit(1)
    d=json.loads(out.stdout[out.stdout.index('{'):]); R=d["runs"]
    m=lambda f: st.mean(f(r) for r in R)
    me=lambda r: r["members"][0]
    print(f"  {i:2d} +{order[i-1]:9s} pull {m(lambda r:r['threatLosses']-r['slips']):.2f}  slips {m(lambda r:r['slips']):.2f}  slipoff {m(lambda r:r['slipOff']):4.1f}s  off {m(lambda r:r['offTank']):5.1f}s  taken {m(lambda r:me(r)['damageTaken']):8.0f}  dealt {m(lambda r:me(r)['damageDealt']):8.0f}  fight {m(lambda r:max(r['killedAt']) if r['killedAt'] else 0):4.0f}s",flush=True)
