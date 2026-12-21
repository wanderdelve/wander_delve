"""dru_tal2.py LEVEL FOCUS [pack]: as dru_tal.py, but on packs full play is the greedy-curve script's FULL_P (dru_tal.py's pk swap missed Claw, so its full pack play had no Spin)."""
from dru_pcurve import FULL_P,idof
import json,subprocess,os,sys
base=json.load(open(os.environ.get('FP','fang_final.json')))
L=int(sys.argv[1]); F=sys.argv[2] if len(sys.argv)>2 else "haste"; pack=sys.argv[3] if len(sys.argv)>3 else "1"
RUNS=os.environ.get("RUNS","12")
def run(tal,extra={},names="full,lean,trim"):
    ex=dict(extra)
    if pack!="1":
        FP_=[x for x in FULL_P if not ("hunt" in (extra.get("rot") or "") and idof(x)=="frenzdru")]
        fn=f"dru_tal2_{os.getpid()}.json"; json.dump({"full":FP_},open(fn,"w")); ex["extra"]=fn
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**ex})],check=True)
    o=subprocess.run([os.environ.get("PR","./pr"),"dru",str(L),pack,"360",RUNS,os.environ.get("TIER","uncommon"),"5","0","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":F,"SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps(tal)})
    if o.returncode: print(o.stderr[-600:]); sys.exit(1)
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
C=json.loads(os.environ["C"]) if "C" in os.environ else [
 ["none",{},{}],
 ["Double Claw",{"15":"tdclawdr"},{}],
 ["Fresh Wound",{"15":"tfreshdr"},{}],
 ["Reliability",{"15":"trelydru"},{"rot":"rely"}],
 ["Wide Wounds",{"45":"twidewdr"},{}],
 ["Rip Wide",{"45":"tripwddr"},{"rot":"rip"}],
 ["One Wound",{"45":"towndru"},{"rot":"own"}],
 ["Lead Wolf",{"55":"tleadwdr"},{}],
 ["Endless Frenzy",{"55":"tendfdr"},{}],
 ["Hunt as One",{"55":"thuntdr"},{"rot":"hunt"}]]
b=None
for n,t,x in C:
    if any(int(k)>L for k in t): continue
    r=run(t,x); b=b or r["full"]
    print(f"{n:32s} full {r['full']/b*100:5.1f}%  lean {r['lean']/r['full']*100:.0f}% trim {r['trim']/r['full']*100:.0f}%",flush=True)
