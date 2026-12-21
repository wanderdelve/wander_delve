import bloodmodel as b, json, sys
b.P.update(json.load(open('blood_final2.json')))
G=dict(vers=17.86); FT={"15":"bp","25":"fc","45":"rf","55":"so"}; LT={"15":"cw","25":"ov","45":"sf","55":"so"}
ch=json.loads(sys.argv[1]); P=dict(b.P,**G,**ch)
r=[]
for l in (50,60):
    f=b.measure(l,dict(P,tal=FT,runs=30)); le=b.measure(l,dict(P,tal=LT,runs=30)); tr=b.measure(l,dict(P,tal=FT,runs=30))
    r.append(f"{l}: lean {f['full'][0]/le['lean'][0]*100:.0f}% trim {f['full'][0]/f['trim'][0]*100:.0f}% falls {le['lean'][1]:.2f} | pull4 lean {b.pull(l,'lean',4,dict(P,tal=LT))*100:.0f} full {b.pull(l,'full',4,dict(P,tal=FT))*100:.0f}")
print(ch," || ".join(r),flush=True)
