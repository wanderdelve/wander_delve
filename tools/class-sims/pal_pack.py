"""pal_pack.py PARAMS SPEC 'LEVEL:a,b,c;LEVEL:...' PACK: each prefix of a greedy order, plus auto alone, against full play, on a pack."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); spec=sys.argv[2]; orders=sys.argv[3]; pack=sys.argv[4]
FULL=["dowrapal","outpopal","llighpal","sentnpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal",["hstrkpal","has(tbedgepa)"],"sweeppal","hstrkpal"]
TAL={"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}; FOC="crit"; FB="0"
name=lambda a: a if isinstance(a,str) else a[0]
def rot(S): return [a for a in FULL if name(a) in S]
def runp(rots,l):
    json.dump(rots,open("pal_gx.json","w"))
    q=dict(p,extra="pal_gx.json") if spec=="avenger" else dict(p,dextra="pal_gx.json")
    subprocess.run(["python3","gen_pal.py",json.dumps(q)],check=True)
    o=subprocess.run(["./pr2","pal",str(l),pack,"360","16","uncommon","5",FB,"brief",",".join(["full"]+list(rots))],capture_output=True,text=True,env={**os.environ,"FOCUS":FOC,"SPEC":spec,"CLASS":"paladin","TALENTS":json.dumps(TAL)})
    return {x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
for part in orders.split(";"):
    l,o=part.split(":"); o=o.split(","); l=int(l)
    rs={"none":[["renewpal","health < 1"]]}
    for i in range(1,len(o)+1): rs[f"p{i}"]=rot(o[:i])
    r=runp(rs,l); f=r["full"]
    print(f"{l} pack{pack}: auto {r['none']/f*100:.0f}, "+", ".join(f"{o[i-1]} {r[f'p{i}']/f*100:.0f}" for i in range(1,len(o)+1)),flush=True)
