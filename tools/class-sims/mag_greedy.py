"""mag_greedy.py PARAMS: Elemental's greedy build at each level. Each step adds the ability that raises full-play-filtered
output most per unit of complexity (1 core, 2 for a cooldown of a minute or more). Prints the order and the curve."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])) if len(sys.argv)>1 and sys.argv[1].endswith(".json") else {}
TAL=json.loads(os.environ.get("TAL",'{"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}'))
FOCUS=os.environ.get("FOCUS","versatility")
FULL=["btstormm","bmomentm","rstormmg","sentinmg",["drawinmg","mana.percent < 5"],"quakemag",["ispearmg","has(sinstspm)"],["ispearmg","has(sbficemg)"],
      ["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","shjoltmg","fireball","ispearmg"]
PACKFULL=["btstormm","bmomentm","rstormmg","sentinmg",["drawinmg","mana.percent < 5"],"quakemag",["ispearmg","has(sinstspm)"],["ispearmg","has(sbficemg)"],
      ["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","shjoltmg","forkmage","fireball","ispearmg"]
LEARN=dict(forkmage=10,fireball=10,fjoltmag=10,ispearmg=12,frjoltmg=16,shjoltmg=20,bmomentm=20,rstormmg=24,quakemag=30,sentinmg=36,drawinmg=46,btstormm=60)
LEARN.pop("btstormm"); PK=os.environ.get("PACK","1")!="1"  # pack play holds Rising Storm until Draw In (46): before that, haste only drains the bar sooner
if p.get("packrot"): PACKFULL=[a for a in p["packrot"] if (a[0] if isinstance(a,list) else a)!="fireball"]
if os.environ.get("PACK","1")!="1":
    FULL=PACKFULL; LEARN={a:v for a,v in LEARN.items() if any((x[0] if isinstance(x,list) else x)==a for x in FULL)}
else: LEARN.pop("forkmage")
CX=dict(bmomentm=2,rstormmg=2,sentinmg=2,drawinmg=2,btstormm=2)
ab=lambda a:a[0] if isinstance(a,list) else a
def rot(S): return [a for a in FULL if ab(a) in S]
def measure(l,sets):
    kit=[a for a in LEARN if LEARN[a]<=l and not (PK and a=="rstormmg" and l<46)]; sets=list(sets)+[kit]
    ex={f"g{i}":rot(S) for i,S in enumerate(sets)}
    json.dump(ex,open(os.environ.get("MAGDIR","mag")+"_gx.json","w"))
    subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":os.environ.get("MAGDIR","mag")+"_gx.json"})],check=True)
    tal={k:v for k,v in TAL.items() if int(k)<=l}
    o=subprocess.run(["./pr2",os.environ.get("MAGDIR","mag"),str(l),os.environ.get("PACK","1"),os.environ.get("SECS","360"),os.environ.get("RUNS","8"),"uncommon","30","0","brief",",".join(list(ex))],capture_output=True,text=True,env={**os.environ,"FOCUS":FOCUS,"SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps(tal)})
    if o.returncode: print(o.stderr[-500:]); sys.exit(1)
    d={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    return d[f"g{len(sets)-1}"],[d[f"g{i}"] for i in range(len(sets)-1)]
def main():
  for l in [int(x) for x in os.environ.get("LV","10 20 30 40 50 60").split()]:
      kit=[a for a in LEARN if LEARN[a]<=l and not (PK and a=="rstormmg" and l<46)]; S=[]; curve=[]
      while len(S)<len(kit):
          cand=[a for a in kit if a not in S]
          full,out=measure(l,[S+[a] for a in cand])
          prev=curve[-1][1] if curve else 0
          if not S: i=max(range(len(cand)),key=lambda i:out[i])
          else: i=max(range(len(cand)),key=lambda i:(out[i]-prev*full)/CX.get(cand[i],1))
          S.append(cand[i]); curve.append((cand[i],out[i]/full))
      print(f"{l}: "+", ".join(f"{a} {s*100:.0f}" for a,s in curve),flush=True)

if __name__=="__main__": main()
