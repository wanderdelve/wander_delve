"""search.py LEVEL TALENTS PARAMS [max buttons]: evolves rotations and prints the best against the written ones."""
import json,random,subprocess,sys,os
lv,tal,par=sys.argv[1],sys.argv[2],json.load(open(sys.argv[3])); cap=int(sys.argv[4]) if len(sys.argv)>4 else 99
random.seed(int(os.environ.get("SEED","1")))
AB=["slamxwar","jabxxwar","wreckwar","flankwar","finiswar","haymawar","cleavwar","whirlwar","chargwar","spreewar","serrawar","wcryxwar","warpawar","swindwar"]
CO=[None,None,None,"rage >= 30","rage >= 50","rage >= 70","rage >= 90","rage < 30","rage < 60","has(sspreewa)","has(sserrawa)","!target.has(soutfwar)","target.has(soutfwar)","has(sexposed)","ready(spreewar)","!ready(wreckwar)","cooldown(wreckwar) > 4","cooldown(wreckwar) < 2","cooldown(spreewar) > 30","cooldown(serrawar) > 30","cooldown(haymawar) > 2","time < 1","cooldown(wcryxwar) > 60"]
def ev(pop,runs=2,secs=240):
    json.dump({f"r{i}":p for i,p in enumerate(pop)},open("extra.json","w"))
    subprocess.run(["python3","gen.py",json.dumps({**par,"extra":"extra.json"})],check=True)
    o=subprocess.run(["./pr",".",lv,os.environ.get("PACK","1"),str(secs),str(runs),"uncommon","5","0","brief"],capture_output=True,text=True,env={**os.environ,"TALENTS":tal})
    d={}
    for l in o.stdout.splitlines():
        if "%" in l: d[l.split()[0]]=float(l.split()[1])
    if not d: sys.exit(o.stderr[-800:])
    return d
n=lambda p:len({a for a,_ in p})
def mut(p,q):
    p=[list(x) for x in p]
    for _ in range(random.choice([1,1,2,3])):
        k=random.random()
        if k<.3 and len(p)>1: i=random.randrange(len(p)); x=p.pop(i); p.insert(random.randrange(len(p)+1),x)
        elif k<.5 and len(p)>1: p.pop(random.randrange(len(p)))
        elif k<.75: p.insert(random.randrange(len(p)+1),[random.choice(AB),random.choice(CO)])
        elif k<.9: p[random.randrange(len(p))][1]=random.choice(CO)
        else: i=random.randrange(len(q)+1); p=p[:random.randrange(len(p)+1)]+[list(x) for x in q[i:]]
    return p if p and n(p)<=cap and len(p)<22 else None
full=[[a,c] for a,c in [("wcryxwar",None),("serrawar",None),("spreewar",None),("chargwar","time < 1"),("warpawar","cooldown(wreckwar) > 4"),("wreckwar",None),("flankwar",None),("haymawar",None),("finiswar",None),("jabxxwar",None),("slamxwar",None)]]
base=full if cap>20 else [["wreckwar",None],["slamxwar",None]]
pop=[base]; best=[]
for g in range(int(os.environ.get("GENS","14"))):
    new=[]
    while len(new)<50:
        m=mut(random.choice(pop),random.choice(pop))
        if m: new.append(m)
    new+=pop[:6]; d=ev(new); s=sorted(range(len(new)),key=lambda i:-d[f"r{i}"]); seen=[];pop=[]
    for i in s:
        if new[i] not in pop: pop.append(new[i])
        if len(pop)==14: break
d=ev(pop,16,360); s=sorted(range(len(pop)),key=lambda i:-d[f"r{i}"])
print({k:round(v,1) for k,v in d.items() if not k.startswith("r")})
for i in s[:2]: print(f"{d[f'r{i}']:.1f} = {d[f'r{i}']/d['full']*100:.1f}% of full, {n(pop[i])} buttons:"," > ".join(a[:6]+(f"[{c}]" if c else "") for a,c in pop[i]))
