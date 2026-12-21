g=open('gen.py').read()
def r(a,b):
    global g
    assert g.count(a)==1,(a,g.count(a)); g=g.replace(a,b)
r('    spec=["wreckwar"','''    A.append(ab("swindwar","Second Wind",6,[st("ssecondw")],0,60,"self",tags=["heal"]))
    spec=["wreckwar"''')
r('''    sp={"id":"destroyer"''','''    mod=lambda ids,ch,**k:{"type":"modify","abilities":ids,"change":ch,**k}
    trig=lambda on,eff,**k:{"type":"trigger","on":on,"effect":eff,**k}
    cdr=lambda ids,**k:{"type":"cooldown","affects":"self","abilities":ids,**k}
    S.append(buff("ssecondw","Second Wind",[{"type":"periodic","every":1,"does":"heal","amount":{"maxHealth":.025}},
        {"type":"periodic","every":1,"does":"resource","resource":"rage","amount":3,"when":[{"status":"tangryxx","on":"self"}]}],10))
    S.append(buff("sfreesla","Free Slam",[mod(["slamxwar"],"cost",resource="rage",set=0)],10,consumedBy={"abilities":["slamxwar"]}))
    S.append(buff("sexposed","Exposed",[{"type":"modify","abilities":["finiswar"],"ignores":["requires"]}],15,consumedBy={"abilities":["finiswar"]}))
    T={"15":[("theavyxx","Heavy Slam",[mod(["slamxwar"],"cost",resource="rage",set=P['heavyc']),mod(["slamxwar"],"damage",multiply=P['heavy'])]),
             ("tquickxx","Quick Hands",[trig("crit",cdr(["jabxxwar"],reset=True),**P['quickk'])]),
             ("twidexxx","Wide Arc",[trig("cast",st("sfreesla"),abilities=["cleavwar"],atTargets=2)])],
       "25":[("tangryxx","Angry Breath",[{"type":"none"}])],
       "45":[("texposed","Exposed",[trig("cast",st("sexposed"),abilities=["flankwar"])])],
       "55":[("topenwxx","Open Wounds",[{"type":"modify","abilities":["wreckwar"],"addEffects":[{"type":"consume","affects":"target","status":"sbleedwa","dealsLeft":P['openw'],"when":[{"status":"sserrawa","on":"self"}]}]}]),
             ("trestlxx","Restless",[trig("cast",cdr(["spreewar"],by=P['restl']),abilities=["flankwar"])])]}
    for t in T.values():
        for i,n,e in t: S.append({"id":i,"name":n,"kind":"hidden","effects":e})
    talents={k:[{"id":i,"name":n,"grants":[{"status":i}]} for i,n,e in t] for k,t in T.items()}
    sp={"id":"destroyer"''')
r('"specializations":[sp],','"specializations":[sp],"talents":talents,')
r("hayt=2)","hayt=2,heavyc=30,heavy=2.2,quickk={},openw=1,restl=5,extra=None)")
r('    out=[]\n','''    if P['extra']: R.update(json.load(open(P['extra'])))
    out=[]
''')
r('            if a=="*": L+=ex','''            if isinstance(a,list): L.append(u(*a))
            elif a=="*": L+=ex+([] if low else [u("finiswar","has(sexposed)")])''')
open('gen.py','w').write(g)
