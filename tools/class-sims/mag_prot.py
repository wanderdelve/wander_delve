"""mag_prot.py PARAMS OVERRIDES ROTS.json: compare pack rotations (pack of PACK, 60 s) at LV."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); p.update(json.loads(sys.argv[2])); D=os.environ.get("MAGDIR","mag")
ex=json.load(open(sys.argv[3])); json.dump(ex,open(D+"_px.json","w"))
subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":D+"_px.json"})],check=True,env={**os.environ,"MAGDIR":D})
TAL=json.loads(os.environ.get("TAL",'{"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}'))
for l in [int(x) for x in os.environ.get("LV","30 60").split()]:
  o=subprocess.run(["./pr2",D,str(l),os.environ.get("PACK","4"),os.environ.get("SECS","60"),os.environ.get("RUNS","12"),"uncommon","30","0","brief",",".join(ex)],capture_output=True,text=True,env={**os.environ,"FOCUS":"versatility","SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=l})})
  if o.returncode: print(o.stderr[-400:]); sys.exit(1)
  d={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}; b=max(d.values())
  print(l," ".join(f"{k} {v/b*100:.0f}" for k,v in d.items()),flush=True)
