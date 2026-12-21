"""mag_btal.py PARAMS [gear json]: each Blood talent against none, full play's mana and lean's, by tier."""
import bloodmodel as b, json, sys
b.P.update(json.load(open(sys.argv[1]))); g=json.loads(sys.argv[2]) if len(sys.argv)>2 else {"vers":20}
TIERS={"15":(["cw","bp","bb"],(20,40)),"25":(["ov","fc","sp"],(30,60)),"45":(["rf","sf","lp"],(50,60)),"55":(["fe","so","st"],(60,))}
base=json.loads(sys.argv[3]) if len(sys.argv)>3 else {}
for tier,(opts,lvs) in TIERS.items():
    for l in lvs:
        P=dict(b.P,runs=40,**g,tal=base); o=b.measure(l,P); f0,l0=o['full'][0],o['lean'][0]
        row=[]
        for x in opts:
            P=dict(b.P,runs=40,**g,tal=dict(base,**{tier:x})); o=b.measure(l,P)
            row.append(f"{x} full {f0/o['full'][0]*100:.0f}% lean {l0/o['lean'][0]*100:.0f}% falls {o['full'][1]:.2f}/{o['lean'][1]:.2f}")
        print(tier,l," | ".join(row),flush=True)
