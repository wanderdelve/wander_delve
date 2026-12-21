"""dru_pfull.py PARAMS LEVEL PACK: candidate full rotations, plus auto-only, on PACK targets."""
import json,subprocess,os,sys
base=json.load(open(sys.argv[1])); L=sys.argv[2]; pack=sys.argv[3]
CD=["redmndru","packxdru","frenzdru",["drinkdru","energy < 30"],["lungedru","time < 1"],["scentdru","target.has(sbleedru) || target.has(sowndrux)"]]
BO=["bleeddru","points >= 5 && (!target.has(sbleedru) || (!has(tripwddr) && target.refreshable(sbleedru)))"]
TE=["tearxdru","target.refreshable(steardru) && points < 5"]
BI=["bitexdru","points >= 5"]; SP=["spinxdru","points < 5"]
R={"auto":[["clawxdru","energy > 1000"]],"single":CD+[BO,TE,BI,"clawxdru"],"spin":CD+[BO,BI,SP,"clawxdru"],"spintear":CD+[BO,TE,BI,SP,"clawxdru"],
   "spinonly":CD+[BI,SP,"clawxdru"],"spinbite":CD+[BI,"spinxdru"],"spinnobo":CD+[TE,BI,SP,"clawxdru"]}
json.dump(R,open("dru_pfull_extra.json","w"))
subprocess.run(["python3","gen_dru.py",json.dumps({**base,"extra":"dru_pfull_extra.json"})],check=True)
TAL=json.loads(os.environ.get("TAL",'{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}'))
o=subprocess.run(["./pr2","dru",L,pack,"360",os.environ.get("RUNS","6"),"uncommon","5","0","brief","full,"+",".join(R)],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=int(L)})})
print(o.stdout or o.stderr[-800:])
