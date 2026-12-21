"""mag_mast.py PARAMS [overrides]: Elemental's long fight (360 s, full) in each gear lean at 30 and 60, best of talent sets, with each
ability's share and uses, and two chill-first variants, to see what mastery is worth and whether it bends play."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1]))
if len(sys.argv)>2: p.update(json.loads(sys.argv[2]))
D=os.environ.get("MAGDIR","md_ms")
FULL=None
ex={"chill1":["bmomentm","rstormmg","sentinmg",["drawinmg","mana.percent < 5"],"quakemag",["ispearmg","has(sbficemg)"],["ispearmg","has(sinstspm)"],["ispearmg","has(sicermag)"],["frjoltmg","target.refreshable(schilmag)"],["fjoltmag","target.refreshable(sburnmag)"],"shjoltmg","fireball","ispearmg"],
    "bothup":["bmomentm","rstormmg","sentinmg",["drawinmg","mana.percent < 5"],"quakemag",["fjoltmag","target.refreshable(sburnmag)"],["frjoltmg","target.refreshable(schilmag)"],["ispearmg","has(sbficemg)"],["ispearmg","has(sinstspm)"],["ispearmg","has(sicermag)"],"shjoltmg","ispearmg"]}
json.dump(ex,open(D+"_mx.json","w"))
subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":D+"_mx.json"})],check=True,env={**os.environ,"MAGDIR":D})
T={30:(50.5,1.25),60:(139.4,1.4)}
TAL={30:{"15":"tbackfmg"},60:{"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}}
for L in (30,60):
    for f in ("","crit","haste","versatility","mastery"):
        o=subprocess.run(["./pr2",D,str(L),"1","360","6","uncommon","30","0","full","full,chill1,bothup"],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps(TAL[L])})
        L2=o.stdout.splitlines(); rows=[x for x in L2 if "%" in x and "high" in x]
        full=float(rows[0].split()[1]); b,m=T[L]
        brk=L2[1].strip() if f in ("","mastery") else ""
        print(L,f or "even",f"full {full/b/m:.3f}"," ".join(f"{r.split()[0]} {float(r.split()[1])/full*100:.0f}%" for r in rows[1:]),"|",brk[:260],flush=True)
