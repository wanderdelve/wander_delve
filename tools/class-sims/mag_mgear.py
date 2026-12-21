"""mag_mgear.py PARAMS OVERRIDES: Elemental's full long fight (360 s) in each gear lean at 30 and 60, as a share of the best."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); p.update(json.loads(sys.argv[2])); D=os.environ.get("MAGDIR","md_ma")
subprocess.run(["python3","gen_mage.py",json.dumps(p)],check=True,env={**os.environ,"MAGDIR":D})
TAL={30:{"15":"tbackfmg"},60:{"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}}
for L in (30,60):
    r={}
    for f in ("","crit","haste","versatility","mastery"):
        o=subprocess.run(["./pr2",D,str(L),"1","360","6","uncommon","30","0","full","full"],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps(TAL[L])})
        x=o.stdout.splitlines(); r[f or "even"]=(float(x[0].split()[1]),x[1].strip())
    b=max(v[0] for v in r.values())
    print(L," ".join(f"{k} {v[0]/b*100:.0f}%" for k,v in r.items()),"| mastery play:",r["mastery"][1][:200],flush=True)
