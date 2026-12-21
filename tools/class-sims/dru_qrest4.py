"""dru_qrest4.py: as dru_qrest3, but each cooldown fires after the stealth Lunge, and the cooldown fights rotate through every 1-2 minute cooldown known: pace is total damage over total time across one fight without a cooldown and one with, for each cooldown (the coordinator, 2026-12-19).

dru_qrest3.py: as dru_qrest2, but quest pace is total damage over total time across the two fights (the user, 2026-12-19): with equal mob health, the harmonic mean of the two fights' paces.

dru_qrest2.py PARAMS [levels]: quest pace with a flat 8.5 s rest per fight for every spec (the user, 2026-12-18).
The self-heal model below is kept for reference; only the flat rest is used.

Damage spec (Fang): quest pace q is the average of the reduced rotation without 2-minute cooldowns and the same with
its best one 2-minute cooldown (one every other fight). Kill time tk = kt/m/q. Health lost per kill L = the sim's
damage taken a second times tk, less what the 25 recovery talent heals in that time (15% of health a minute).
Between pulls it casts Mend (instant, 6 s cooldown, 20% of its health, 10.9% of its mana): n = L/0.20 casts, the first
right away, so healing takes (n-1)*6 s when n > 1. Mana comes back at 2% a second in and out of a fight (the
engine's), so n Mends need n*10.9/2 s of regen, of which the fight itself supplies tk. Rest = the longer of the two
waits, and what Mend leaves is rested off at the engine's 0.5% a second standing.

Life: its solo rotation (Bramble Patch, Nettle, Briar Bolt) in the sim, kill time tkL = kt/m/qL. It heals the
health it lost (taken * tkL) between pulls with Deep Mend (3 s cast, 40% of health, 17.4% of mana), and rests for
mana when its spells and heals outrun 2% a second. Target: Life's kills a second (tkL + restL) are 75% of Fang's
(tk + rest)."""
import json,subprocess,os,sys,math
from dru_pcurve import FULL_S,idof
from dru_curve_lib import T
base=json.load(open(sys.argv[1])); base.update(json.loads(os.environ.get("X","{}")))
CDL={"frenzdru":24,"drinkdru":26,"packxdru":50,"redmndru":60}
_QT=json.loads(os.environ.get("QTAL","{}")).values()
if "thuntdr" in _QT: CDL.pop("frenzdru")  # Hunt as One's Frenzy comes with Call the Pack
nocd=[x for x in FULL_S if idof(x) not in CDL and not (idof(x)=="frenzdru")]
if "trelydru" in _QT: nocd=[["tearxdru","!target.has(steardru) && points < 5"] if idof(x)=="tearxdru" else x for x in nocd]
if "towndru" in _QT: nocd=[x for x in nocd if idof(x)!="bleeddru"]
ex={"q0":nocd}
li=[i for i,x in enumerate(nocd) if idof(x)=="lungedru"][0]
for c in CDL: ex["q_"+c]=nocd[:li+1]+[c if c!="drinkdru" else ["drinkdru","energy < 30"]]+nocd[li+1:]
fn=f"dru_qrest4_{os.getpid()}.json"; json.dump(ex,open(fn,"w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":fn})],check=True); os.remove(fn)
TAL=json.loads(os.environ.get("QTAL",'{"15":"tdclawdr","25":"tfedxxdr","45":"tripwddr","55":"tleadwdr"}'))
COST={"briarxdr":base.get("cbb",4),"nettlxdr":base.get("cnt",4),"brambldr":base.get("cbr",6)}
def run(L,spec,names,before,brief="brief",dist=None):
    b,m,kt=T[L]
    o=subprocess.run([os.environ.get("PR","./pr2"),"dru",str(L),"1",str(kt/m),os.environ.get("RUNS","60"),"uncommon",dist or os.environ.get("QDIST","12"),"1",brief,names],capture_output=True,text=True,
      env={**os.environ,"FOCUS":"haste","SPEC":spec,"CLASS":"druid","BEFORE":before,"TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L} if spec=="fang" else {})})
    return o.stdout
def parse(out):
    return {x.split()[0]:(float(x.split()[1]),float(x.split()[-1])) for x in out.splitlines() if "taken" in x}
for L in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    b,m,kt=T[L]; ft=kt/m
    f=parse(run(L,"fang",",".join(n for n in ex if n=="q0" or CDL[n[2:]]<=L),os.environ.get("QBEFORE","poolxdru,stealth")))
    q0,tak=f["q0"][0]/b/m,f["q0"][1]; cds={k[2:7]:v[0]/b/m for k,v in f.items() if k!="q0"}
    q=2*len(cds)/sum(1/q0+1/v for v in cds.values()) if cds else q0
    tk=ft/q; R=8.5
    out=run(L,"life","lsolo","",dist=os.environ.get("LDIST","30")); qL=parse(out)["lsolo"][0]/b/m; tkL=ft/qL
    need_tkL=(tk+R)/.75-R; need_q=ft/need_tkL
    print(L,f"Fang fight pace {q:.2f} (no cd {q0:.2f}, cds { {k:round(v,2) for k,v in cds.items()} }), kill {tk:.1f}s, with rest {ft/(tk+R):.2f} | Life fight pace {qL:.2f}, kill {tkL:.1f}s, target {need_q:.2f} (kill {need_tkL:.1f}s), with rest {ft/(tkL+R):.2f} = {(tk+R)/(tkL+R)*100:.0f}% of Fang's kills",flush=True)
