"""pal_tank.py PARAMS LEVEL ORDER [RUNS] [PACK]: Defender in a group with two full-play Avengers (pack rotation) on a
pack, one run per prefix of ORDER (auto first, then each ability). Taunt is always there to win loose mobs back; dealers
wait the default threat wait. Reports per prefix: threat losses a fight, seconds off the tank, the tank's damage taken
and dealt, and fight length."""
import json,subprocess,sys,os,statistics as st
P=sys.argv[1]; level=int(sys.argv[2]); order=[x for x in sys.argv[3].split(',') if x]; runs=sys.argv[4] if len(sys.argv)>4 else "40"; pack=int(sys.argv[5]) if len(sys.argv)>5 else 4
DFULL=[["rushipal","time < 1"],["unbrkpal","time > 5"],["rshldpal","!has(srshldpa)"],"hstrkpal","rblowpal","swdefpal"]
AV=["dowrapal","outpopal","llighpal","sentnpal","sweeppal","ringxpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal"]
u=lambda a,c=None: {"use":a,"if":c} if c else {"use":a}
U=lambda a: u(*a) if isinstance(a,list) else u(a)
name=lambda a: a if isinstance(a,str) else a[0]
def tlist(s): return [u("tauntpal","wrath > 500")]+[U(a) for a in DFULL if name(a) in s]
rots=[{"name":f"t{i}","spec":"defender","for":"tanking","lists":{"main":tlist(order[:i])}} for i in range(0,len(order)+1)]
rots.append({"name":"afull","spec":"avenger","for":"damage","lists":{"main":[U(a) for a in AV]}})
json.dump({"class":"stock-system:paladin","rotations":rots,"focuses":[{"name":"crit","weights":{"critRating":1}}]},open("pal_tankrot.json","w"))
p=json.load(open(P)); subprocess.run(["python3","gen_pal.py",json.dumps(p)],check=True)
TD={k:v for k,v in {"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}.items() if int(k)<=level}
TA={k:v for k,v in {"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}.items() if int(k)<=level}
here=os.getcwd()
for i in range(int(os.environ.get("FROM",0)),len(order)+1):
    cfg={"world":"pal_pk/fixture-world","class":"stock-system:paladin","level":level,"specialization":"defender","talents":TD,
         "typical":{"quality":"uncommon","focus":{"critRating":1}},"creature":"gobl0001","creatureLevel":level,"distance":20,"arena":200,
         "layout":{"kind":"camp","count":pack,"spacing":8},"role":"tank","targeting":"focus","limit":300,"sloppiness":"perfect",
         "bot":{"rotation":f"t{i}","rotations":f"{here}/pal_tankrot.json"},
         "group":[{"class":"stock-system:paladin","level":level,"specialization":"avenger","talents":TA,"role":"damage","sloppiness":"perfect",
                   "typical":{"quality":"uncommon","focus":{"critRating":1}},"bot":{"rotation":"afull","rotations":f"{here}/pal_tankrot.json"}} for _ in range(2)]}
    json.dump(cfg,open("pal_tankcfg.json","w"))
    out=subprocess.run([os.environ.get("BOT","war_target/release/wanderdelve-botsim"),"--runs",runs,"--json","pal_tankcfg.json"],env=dict(os.environ,DELVE_PACKAGES=f"{here}/pal_pk"),capture_output=True,text=True)
    if out.returncode: print(out.stderr[-2000:]); sys.exit(1)
    d=json.loads(out.stdout[out.stdout.index('{'):]); R=d["runs"]
    m=lambda f: st.mean(f(r) for r in R)
    me=lambda r: r["members"][0]
    print(f"  {i:2d} +{(order[i-1] if i else 'auto'):9s} pull {m(lambda r:r['threatLosses']-r['slips']):.2f}  slips {m(lambda r:r['slips']):.2f}  slip-off {m(lambda r:r['slipOff']):4.1f}s  all-off {m(lambda r:r['offTank']):5.1f}s  taken {m(lambda r:me(r)['damageTaken']):8.0f}  dealt {m(lambda r:me(r)['damageDealt']):8.0f}  fight {m(lambda r:max(r['killedAt']) if r['killedAt'] else 0):4.0f}s",flush=True)
