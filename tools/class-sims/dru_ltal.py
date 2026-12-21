import healmodel as h,json,sys,os
h.P.update(json.load(open(os.environ.get('LF','life_final2.json')))); h.P.update(gvers=20)
if os.environ.get('X'): h.P.update(json.loads(os.environ['X']))
TIERS={15:['rising','fbark','sap'],25:['clean','tithe','well'],45:['late','seed','wind'],55:['steady','qseason','downpour']}
L=int(sys.argv[1]); base=json.loads(sys.argv[2]) if len(sys.argv)>2 else []
RUNS=int(os.environ.get('RUNS',30))
def meas(tal):
    P=dict(h.P,tal=tuple(tal),runs=RUNS); o=h.measure(L,P)
    return o
b=meas(base); bf=b['full'][0]
print(f"{L} base {base}: full {bf:.3f} lean {bf/b['lean'][0]*100:.0f}% trim {bf/b['trim'][0]*100:.0f}% pull4 {h.pull(L,'full',4,dict(h.P,tal=tuple(base)))*100:.0f}%")
for tl,opts in TIERS.items():
    if tl>L or any(o in base for o in opts): continue
    for o in opts:
        r=meas(base+[o]); f=r['full'][0]
        print(f"  {tl} {o:9s} full {bf/f*100:5.1f}%  lean {f/r['lean'][0]*100:.0f}% trim {f/r['trim'][0]*100:.0f}% falls {r['full'][1]:.2f}/{r['lean'][1]:.2f} pull4 {h.pull(L,'full',4,dict(h.P,tal=tuple(base+[o])))*100:.0f}%",flush=True)
