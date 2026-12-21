"""dru_flev.py OVERRIDES LEVELS: per level, rescale fmul so single-target full play meets its target, then the single prefix shares. Writes the fmul it found to dru_flev_out.json."""
import json,subprocess,os,sys,re
O=json.loads(sys.argv[1]); base=json.load(open(os.environ.get("FP","fang_final_curve.json"))); base.update(O)
ORD={10:"clawx,bitex,tearx",20:"clawx,bleed,tearx,bitex,lunge",30:"clawx,bleed,tearx,bitex,frenz,drink,lunge",40:"clawx,bleed,tearx,scent,bitex,frenz,drink,lunge",
     50:"packx,clawx,bleed,bitex,tearx,scent,frenz,drink,lunge",60:"packx,clawx,bleed,bitex,tearx,scent,frenz,redmn,drink,lunge"}
fm=dict(base["fmul"])
for L in [int(x) for x in sys.argv[2].split()]:
    for it in range(3):
        o=subprocess.run(["python3","dru_pfit.py",json.dumps({**O,"fmul":sorted(fm.items())}),str(L),"1",os.environ.get("ORDER_"+str(L),ORD[L])],capture_output=True,text=True,env={**os.environ,"FP":os.environ.get("FP","fang_final_curve.json")}).stdout.strip()
        r=float(re.search(r"full ([\d.]+)",o).group(1))
        if abs(r-1)<.03: break
        fm[L]=round(fm[L]/r**1.15,3)
    print(o,f"(fmul {fm[L]})",flush=True)
json.dump(sorted(fm.items()),open("dru_flev_out.json","w"))
