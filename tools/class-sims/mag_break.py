"""mag_break.py [levels]: Blood's breaking point in the heal model. Incoming damage (tank, party and area hits) is scaled by m;
a fight of SECS holds if nobody falls and the mana spent stays within the bar plus regen. A level holds if HOLD of RUNS seeds hold.
Brackets by doubling, then halves to about 5%."""
import bloodmodel as h,json,os,sys
h.P.update(json.load(open(os.environ.get('BF','blood_final8.json')))); h.P.update(vers=17.86); h.P.update(json.loads(os.environ.get('X','{}')))
# Each rotation in its own best talents, as mag_bfinal.py finds them.
TAL={(30,'full'):{'15':'bb','25':'fc'},(30,'trim'):{'15':'bb','25':'fc'},(30,'lean'):{'15':'bb','25':'ov'},
     (60,'full'):{'15':'cw','25':'fc','45':'sf','55':'so'},(60,'trim'):{'15':'cw','25':'fc','45':'sf','55':'so'},(60,'lean'):{'15':'bp','25':'ov','45':'sf','55':'so'}}
SECS=float(os.environ.get('SECS',60)); RUNS=int(os.environ.get('RUNS',20)); HOLD=float(os.environ.get('HOLD',.9))
def holds(L,rot,m):
    P=dict(h.P,tal=TAL[(L,rot)],secs=SECS,pace=h.P['pace']*m,party=h.P['party']*m,aoe=h.P['aoe']*m); ok=0
    for x in range(RUNS):
        r,falls,_=h.fight(L,rot,x,P); spent=r*SECS/60
        ok+= falls==0 and spent<=1+P['regen']*SECS
    return ok/RUNS>=HOLD
def bp(L,rot):
    lo,hi=0.,1.
    while holds(L,rot,hi): lo,hi=hi,hi*2
    if lo==0:
        lo=hi/2
        while not holds(L,rot,lo): hi,lo=lo,lo/2
    while hi/lo>float(os.environ.get('TOL',1.05)):
        mid=(lo+hi)/2
        if holds(L,rot,mid): lo=mid
        else: hi=mid
    return lo
for L in [int(x) for x in (sys.argv[1] if len(sys.argv)>1 else "30 60").split()]:
    b={r:bp(L,r) for r in ("full","trim","lean")}
    print(L,f"full {b['full']:.2f}x pace, reduced {b['trim']/b['full']*100:.0f}%, lean {b['lean']/b['full']*100:.0f}%",flush=True)
