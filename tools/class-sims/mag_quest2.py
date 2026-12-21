"""mag_quest2.py PARAMS LEVELS: Elemental's quest pace with the user's cooldown rule (a 1-2 min cooldown, Rising Storm,
every other fight; Bright Moment held), best of talent sets and focuses. Also the resting a fight costs: health lost
and net mana, each refilled at a full bar in REST (20) seconds, so the pace counting rest is F/(F+rest)."""
import json,subprocess,os,sys,re
p=json.load(open(sys.argv[1])); D=os.environ.get("MAGDIR","mag")
COST=json.loads(os.environ.get("COSTS",'{}'))
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
SETS={"bf":{"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"},"ss":{"15":"tsecspmg","45":"twildfmg","55":"tqsentmg"},"kq":{"15":"tkindlmg","45":"tlongqmg","55":"tssentmg"}}
solo=p.get("soloadd",[])+["quakemag",["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","fireball"]
json.dump({"solo":solo,"solors":["rstormmg"]+solo},open(D+"_qx.json","w"))
subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":D+"_qx.json"})],check=True,env={**os.environ,"MAGDIR":D})
C=dict(fireball=p.get("cfb",7),fjoltmag=p.get("cfj",4),frjoltmg=p.get("cfrj",4),ispearmg=p.get("cisp",4),shjoltmg=p.get("cshj",4),forkmage=p.get("cfork",8))
REST=float(os.environ.get("REST",20))
for L in [int(x) for x in sys.argv[2].split()]:
  b,m,kt=T[L]; F=kt/m; best=None
  for s,tal in SETS.items():
    for f in ("","crit","haste","versatility"):
      o=subprocess.run(["./pr2",D,str(L),"1",str(F),"60","uncommon",os.environ.get("DIST","12"),"1","full","solo,solors"],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps({k:v for k,v in tal.items() if int(k)<=L})})
      lines=o.stdout.splitlines(); v=[];rest=[]
      for i,x in enumerate(lines):
        if "taken" in x:
          v.append(float(x.split()[1])/b/m); taken=float(x.split()[-1])*F
          mana=sum(C.get(a,0)*float(n)/60*F for a,n in re.findall(r"(\w+) \d+% \(([\d.]+)/min\)",lines[i+1]))
          mana+=(10 if L>=30 else 0)+(8 if L>=36 and "sentinmg" in p.get("soloadd",[]) else 0)-2*F
          rest.append(REST*max(taken,max(0,mana)/100))
      two=L>=24 and p.get("stormcd",120)<=120
      # Total damage over total time: each fight kills a target-health mob, so the fights add their times, F/v each.
      vs=v[:2] if two else v[:1]; pace=len(vs)/sum(1/x for x in vs); r=sum(rest[:len(vs)])/len(vs)
      if not best or pace>best[0]: best=(pace,f"{s},{f or 'even'}",r,F)
  pace,w,r,F=best
  cyc=F/pace+8.5
  print(f"{L} pace {pace:.2f} ({w}) kill {F/pace:.1f}s cycle {cyc:.1f}s (8.5 s rest)",flush=True)
