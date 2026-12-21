import json,subprocess,os,sys
L=sys.argv[1]; base=json.load(open('fang_talents.json'))
def run(t,x,names,f="haste"):
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**x})],check=True)
    o=subprocess.run([os.environ.get("PR","./pr"),"dru",L,"1","360","10","uncommon","5","0","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":f,"SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps(t)})
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
best=run({"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"},{"rot":"rip"},"full")["full"]
for n,t,x in json.loads(sys.argv[2]):
    r=run(t,x,"lean,trim"); print(n,f"lean {r['lean']/best*100:.0f}% trim {r['trim']/best*100:.0f}%",flush=True)
