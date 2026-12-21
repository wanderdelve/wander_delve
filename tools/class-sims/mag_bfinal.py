"""mag_bfinal.py PARAMS: Blood's shares in each gear lean's best, full play in its best talents, lean and reduced in theirs."""
import bloodmodel as b, json, sys, itertools
b.P.update(json.load(open(sys.argv[1])))
GEAR={"versatility":dict(vers=20),"crit":dict(crit=20),"haste":dict(haste=20),"mastery":dict(mast=20),"even":dict(crit=10,haste=10)}
OPT={"15":["cw","bp","bb"],"25":["ov","fc","sp"],"45":["rf","sf","lp"],"55":["fe","so","st"]}
for l in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]:
    best={}
    for g,gv in GEAR.items():
        tiers=[k for k in OPT if int(k)<=l]
        for combo in itertools.product(*[OPT[k] for k in tiers]):
            tal=dict(zip(tiers,combo)); o=b.measure(l,dict(b.P,**gv,tal=tal,runs=20))
            for rot in o:
                if rot not in best or o[rot][0]<best[rot][0]: best[rot]=(o[rot][0],o[rot][1],g,tal)
    f=best['full']
    print(f"{l}: full {f[0]:.2f} bars/min ({f[2]}, {f[3]}) falls {f[1]:.2f} | lean {f[0]/best['lean'][0]*100:.0f}% ({best['lean'][2]}, {best['lean'][3]}) | trim {f[0]/best['trim'][0]*100:.0f}% ({best['trim'][2]})",flush=True)
