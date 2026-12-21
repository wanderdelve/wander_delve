"""mag_btry.py PARAMS OVERRIDE [levels]: Blood's greedy curve with overrides, and four-elite pulls at the 2/3 point."""
import bloodmodel as b, json, sys, mag_bgreedy as g
b.P.update(json.load(open(sys.argv[1]))); b.P.update(json.loads(sys.argv[2]))
for l in [int(x) for x in (sys.argv[3] if len(sys.argv)>3 else "20 30 60").split()]:
    c=g.curve(l)
    k=next((i for i,(a,s,f) in enumerate(c) if s>=.64 and f<.1),len(c)-1); lean=[a for a,_,_ in c[:k+1]]
    b.ROT['sub']=set(lean)|{"ext"}
    pl=b.pull(l,'sub',4,dict(b.P,**g.G,tal=g.FT)); pf=b.pull(l,'full',4,dict(b.P,**g.G,tal=g.FT))
    print(f"{l} {sys.argv[2]}: "+", ".join(f"{a} {s*100:.0f}"+("" if f<0.1 else "x") for a,s,f in c)+f" | lean point {len(lean)}: pull4 {pl*100:.0f}, full {pf*100:.0f}",flush=True)
