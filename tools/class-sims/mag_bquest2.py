"""mag_bquest2.py PARAMS LEVELS [OVERRIDES]: Blood's solo quest pace in the combat sim (Bolt, Snap, Blood Spray), best focus.
Blood heals itself with Pulse between pulls instead of eating (5.25% mana per Pulse, a third of its health), so it rests
only to drink: rest = REST x net mana over a full bar, mana regen 2% a second. Prints raw pace and pace counting rest."""
import json,subprocess,os,sys,re
p=json.load(open(sys.argv[1]))
if len(sys.argv)>3: p.update(json.loads(sys.argv[3]))
D=os.environ.get("MAGDIR","md_bq2"); REST=float(os.environ.get("REST",20))
subprocess.run(["python3","gen_mage.py",json.dumps(p)],check=True,env={**os.environ,"MAGDIR":D})
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
C=dict(bboltmag=p.get("cbbolt",4),bsnapmag=p.get("cbsnap",3),bsprymag=p.get("cbspray",5))
for L in [int(x) for x in sys.argv[2].split()]:
  b,m,kt=T[L]; F=kt/m; best=None
  for f in ("","crit","haste","versatility"):
    o=subprocess.run(["./pr2",D,str(L),"1",str(F),"60","uncommon",os.environ.get("DIST","12"),"1","full",os.environ.get("ROT","bsolo")],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"blood","CLASS":"mage","TALENTS":"{}"})
    lines=o.stdout.splitlines(); x=lines[0]; v=float(x.split()[1])/b/m
    uses=dict((a,float(n)/60*F) for a,n in re.findall(r"(\w+) \d+% \(([\d.]+)/min\)",lines[1]))
    hl=max(0,float(x.split()[-1])*F-p.get("bsprayheal",.03)*uses.get("bsprymag",0))
    mana=sum(C.get(a,0)*n for a,n in uses.items())+hl/.333*5.25-2*F
    r=REST*max(0,mana)/100
    if not best or v>best[0]: best=(v,f or "even",r,hl)
  v,f,r,hl=best
  ecyc=json.loads(os.environ.get("ECYC","{}")).get(str(L)); kill=F/v
  share=f" by cycle {ecyc/(kill+8.5)*100:.0f}% of Elemental" if ecyc else ""
  print(f"{L} raw {v:.2f} ({f}) kill {kill:.1f}s{share}",flush=True)
