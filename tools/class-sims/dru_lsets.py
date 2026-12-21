import json,subprocess,os,sys
L=sys.argv[1]; base=json.load(open(os.environ.get('FT','fang_talents.json'))); base.update(json.loads(sys.argv[2]))
def run(t,x,names):
    subprocess.run(["python3","gen_dru.py",json.dumps({**base,**x})],check=True)
    o=subprocess.run(["./pr2","dru",L,"1","360",os.environ.get("RUNS","8"),"uncommon","5","0","brief",names],capture_output=True,text=True,env={**os.environ,"FOCUS":os.environ.get("F","haste"),"SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru","TALENTS":json.dumps(t)})
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
l=int(L); S={}
for a,ar in (("tdclawdr",""),("trelydru","rely"),("tfreshdr","")):
  for b,br in ((("tripwddr","rip"),("towndru","own")) if l>=45 else ((None,"rip"),)):
    for c,cr in ((("tleadwdr",""),("thuntdr","hunt")) if l>=55 else ((None,""),)):
      t={"15":a}; 
      if b: t["45"]=b
      if c: t["55"]=c
      S[" ".join(x for x in (a,b,c) if x)]=(t,{"rot":",".join(x for x in (ar,br,cr) if x)})
R={k:run(t,x,"full,lean,trim") for k,(t,x) in S.items()}
bf=max(R.items(),key=lambda kv:kv[1]['full']); bl=max(R.items(),key=lambda kv:kv[1]['lean']); bt=max(R.items(),key=lambda kv:kv[1]['trim'])
print(L,f"full {bf[1]['full']:.1f} ({bf[0]}) | lean {bl[1]['lean']/bf[1]['full']*100:.0f}% ({bl[0]}) | trim {bt[1]['trim']/bf[1]['full']*100:.0f}% ({bt[0]})",flush=True)
if os.environ.get("ALL"):
  for k,v in R.items(): print("  ",k,f"full {v['full']/bf[1]['full']*100:.0f} lean {v['lean']/bf[1]['full']*100:.0f} trim {v['trim']/bf[1]['full']*100:.0f}")
