"""dru_qrest.py PARAMS [levels]: quest pace with the user's cooldown rule and rest.
Fang: the reduced rotation without 2-minute cooldowns, averaged with the same plus its best one 2-minute cooldown
(one every other fight). Rest: health lost per kill, back at the engine's 0.5% a second standing.
Life: Briar Bolt, Nettle and Bramble Patch, no rest. Its target is 75% of Fang's kills per second, rest counted."""
import json,subprocess,os,sys
from dru_pcurve import FULL_S,idof
from dru_curve_lib import T
base=json.load(open(sys.argv[1])); base.update(json.loads(os.environ.get("X","{}")))
CDL={"frenzdru":24,"drinkdru":26,"packxdru":50,"redmndru":60}
nocd=[x for x in FULL_S if idof(x) not in CDL]
ex={"q0":nocd}
for c in CDL: ex["q_"+c]=[c if c!="drinkdru" else ["drinkdru","energy < 30"]]+nocd
fn=f"dru_qrest_{os.getpid()}.json"; json.dump(ex,open(fn,"w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":fn})],check=True); os.remove(fn)
TAL={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}
def run(L,spec,names,before):
    b,m,kt=T[L]
    o=subprocess.run(["./pr2","dru",str(L),"1",str(kt/m),os.environ.get("RUNS","60"),"uncommon","12","1","brief",names],capture_output=True,text=True,
      env={**os.environ,"FOCUS":"haste","SPEC":spec,"CLASS":"druid","BEFORE":before,"TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=L} if spec=="fang" else {})})
    return {x.split()[0]:(float(x.split()[1])/b/m,float(x.split()[-1])) for x in o.stdout.splitlines() if "taken" in x}
for L in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    b,m,kt=T[L]; f=run(L,"fang",",".join(n for n in ex if n=="q0" or CDL[n[2:]]<=L),"poolxdru,stealth")
    q0,tk0=f["q0"]; cds={k[2:7]:v[0] for k,v in f.items() if k!="q0"}
    best=max(cds.values()) if cds else q0; q=(q0+best)/2
    tkF=kt/m/q; rest=tk0*tkF/0.005
    l=run(L,"life","lsolo","")["lsolo"][0]
    tgt=.75*(kt/m)/(tkF+rest)*1/(kt/m)*(kt/m)  # kills/s ratio expressed as pace
    tgt=.75*(kt/m)/(tkF+rest)
    print(L,f"Fang quest {q:.2f} (no cd {q0:.2f}, cds {cds}) kill {tkF:.1f}s rest {rest:.1f}s | Life {l:.2f} target {tgt:.2f} ({l/tgt*100:.0f}%)",flush=True)
