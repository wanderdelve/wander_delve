import json,subprocess,os,sys
base=json.load(open(os.environ.get('FP','fang_final.json'))); subprocess.run(["python3","gen_dru.py",json.dumps(base)],check=True)
T={10:(14.7,1.1,13.5),20:(27,1.2,17.9),30:(50.5,1.25,18.9),40:(76.6,1.3,19.9),50:(106,1.35,20.9),60:(139.4,1.4,21.9)}
for L in [int(x) for x in sys.argv[1].split()]:
  b,m,kt=T[L]; out=[]
  for n,t in json.loads(sys.argv[2]):
    o=subprocess.run([os.environ.get("PR","./pr"),"dru",str(L),"1",str(kt/m),"60","uncommon","12","1","brief","solo"],capture_output=True,text=True,env={**os.environ,"FOCUS":"haste","SPEC":"fang","CLASS":"druid","BEFORE":"poolxdru,stealth","TALENTS":json.dumps(t)})
    v=[float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x][0]; out.append(f"{n} {v/b/m:.2f}")
  print(L," | ".join(out),flush=True)
