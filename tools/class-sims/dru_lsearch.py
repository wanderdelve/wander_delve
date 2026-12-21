import json,subprocess,os,sys
L=sys.argv[1]; base=json.load(open('fang_talents.json'))
def run(t,x,names):
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**x})],check=True)
    o=subprocess.run(["./pr2","dru",L,"1","360","8","uncommon","5","0","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps(t)})
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
B={"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}; O={"15":"trelydru","45":"towndru","55":"tleadwdr"}
if int(L)<45: B={"15":"tdclawdr"}; O={"15":"trelydru"}
for ch in json.loads(sys.argv[2]):
    f=run(B,{"rot":"rip",**ch},"full,lean,trim"); o=run(O,{"rot":"rely,own" if int(L)>=45 else "rely,rip",**ch},"full,lean,trim")
    print(ch,f"full {f['full']:.1f} | DC-set lean {f['lean']/f['full']*100:.0f}% trim {f['trim']/f['full']*100:.0f}% | Rely/One-set lean {o['lean']/f['full']*100:.0f}% trim {o['trim']/f['full']*100:.0f}% full {o['full']/f['full']*100:.0f}%",flush=True)
