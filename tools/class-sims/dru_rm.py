"""dru_rm.py VARIANTS-JSON: Red Moon variants at 60 on the shipped record: long fight on one target and a pack of 4
(full play, best talents, against the target), then quest pace."""
import json,subprocess,os,sys
from dru_pcurve import FULL_P
base=json.load(open("druid_final7.json"))
T1={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}; T4={"15":"tdclawdr","45":"twidewdr","55":"tleadwdr"}
env={**os.environ,"SHIP":"1","CLASS":"druid","SPEC":"fang","FOCUS":"haste","BEFORE":"poolxdru"}
for v in json.loads(sys.argv[1]):
    json.dump({"fullp":FULL_P},open("dru_rm_x.json","w"))
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**v,"extra":"dru_rm_x.json"})],check=True,env=env)
    r={}
    for n,pack,t in (("full","1",T1),("fullp","4",T4)):
        o=subprocess.run(["./pr3","dru","60",pack,"360","16","uncommon","5","0","brief",n],capture_output=True,text=True,env={**env,"TALENTS":json.dumps(t)}).stdout
        r[pack]=float([x for x in o.splitlines() if x.startswith(n+" ")][0].split()[1])
    q=subprocess.run(["python3","dru_qrest4.py","druid_final7.json","60"],capture_output=True,text=True,env={**env,"X":json.dumps(v)}).stdout.strip()
    print(v,f"single {r['1']/195.2:.3f} of target, pack4 {r['4']:.1f} |",q.split("|")[0],flush=True)
