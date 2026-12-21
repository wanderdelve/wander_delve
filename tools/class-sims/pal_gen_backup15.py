"""Writes a draft Paladin (Avenger and Defender) and its rotations into pal/main and pal/low copies of stock-system.
'low' lets nothing special happen yet; it's there so the probe's blend works."""
import json,shutil,os,sys
HERE=os.path.dirname(os.path.abspath(__file__)); ROOT=os.path.join(HERE,'..','..')
P=dict(auto=.57,curve=[[10,.7],[60,.7]],
  hs=.30,hscd=4.5,rb=.70,smite=.45,smitecrit=40,ferv=.10,fervd=12,sweep=.25,sweepcd=6,ring=.20,ringcd=10,
  sent=1.15,sentcd=30,sentd=8,ll=.12,llcd=90,
  wswing=.25,whit=.12,wcrit=.5,wcrit18=.8,
  amul=None,dmul=None,dsweep=.30,dsweepcd=6,dblock=15,rshield=80,rshieldd=6,rscost=2,retri=.15,dopen=2.5,dranks=[[10,1.0]],
  pdt=[[10,.85]],pthreat=[[10,1.2],[20,1.3],[30,1.4],[40,1.45],[50,1.5],[60,1.6]],
  extra=None,dextra=None,
  steadyx=.7,steadyn=3,deepw=2,widel=.15,hlight=.03,held=.02,
  shared=.6,longs=2,longmax=1.0,stsent=1.10,longday=1,longdaymax=.67,forked=1.0,onecd=150,stdur=8,t15ranks={},rdycost=2,rdyd=0,newmast=0,mav=3,mdt=.5,mth=1,mthdmg=0,mavranks=[],fervcd=0,rscd=0,rsch=1,
  retl=.03,smitech=1,outpch=0,sentrange=0,sweepranks=[],smiteranks=[],dowx=1,smitech2=0,rushap=0,rushranks=[],dowcd=120,dowd=15,outpd=10,outpcd=120,sololl=0,unbwr=0,fervlv=10,sweeplv=20,sgroup=0,arbcd=-1,arbx=1.0,arbcost=0,dowfree=0,dowcost=0,softcap=0,sweepmax=3,unbcd=180,unbx=.5,unbdur=8,bedge=1.0,bedgesw=0,deepgain=0,lguard=3,lguardup=2,keptv=.9)
if len(sys.argv)>1: P.update(json.loads(sys.argv[1]))
def dmg(c,**k): return {"type":"damage","affects":"target","amount":{"attackPower":c},"school":"holy",**k}
def wrath(n): return {"type":"resource","affects":"self","resource":"wrath","amount":n}
def st(s,to="self"): return {"type":"status","affects":to,"status":s}
def ab(id,name,level,eff,cost=None,cd=0,target="enemy",**k):
    a={"id":id,"name":name,"level":level,"target":target,"effects":eff,"tags":k.pop("tags",["strike"])}
    if target=="enemy": a.update(range=k.pop("range","melee"),school="holy")
    if cost: a["cost"]=cost
    if cd: a["cooldown"]=cd
    a.update(k); return a
W=lambda n:[{"resource":"wrath","amount":n}]
M=lambda n:[{"resource":"mana","percent":n}]
def build():
    sh=[{"wielding":"shield"}]
    SM={"max":P['sweepmax']} if P['sweepmax'] else {}; SC={"softCap":P['softcap']} if P['softcap'] else {}
    A=[ab("hstrkpal","Hallowed Strike",1,[dmg(P['hs'])],M(2),P['hscd'],**({"cooldownGroup":"strike"} if P['sgroup'] else {})),
       ab("rblowpal","Righteous Blow",2,[dmg(P['rb'])],W(1),12),
       ab("renewpal","Renewal",6,[st("srenewpa")],W(1),0,"self",tags=["heal"]),
       ab("smitepal","Smite",10,[dmg(P['smite'])],M(3),10,range=90,tags=["spell"],**({"charges":P["smitech"]} if P["smitech"]>1 else {})),
       ab("fervrpal","Fervor",P["fervlv"],[st("sfervrpa")],W(1),P["fervcd"],"self",gcd=0,tags=["cooldown"]),
       ab("sweeppal","Sweeping Light",P["sweeplv"],[{"type":"damage","affects":"enemies","around":"target","radius":10,**SM,**SC,"amount":{"attackPower":P['sweep']},"school":"holy"}],M(4),P['sweepcd'],**({"cooldownGroup":"strike"} if P['sgroup'] else {})),
       ab("outpopal","Outpouring",24,[st("soutpopa")],None,P["outpcd"],"self",gcd=0,tags=["cooldown"]),
       ab("ringxpal","Ring of Light",30,[{"type":"damage","affects":"enemies","radius":12,**SC,"amount":{"attackPower":P['ring']},"school":"holy"}],M(5),P['ringcd']),
       ab("sentnpal","Sentence",40,[st("ssentnpa","target")],M(3),P['sentcd'],**({"range":P["sentrange"]} if P["sentrange"] else {})),
       ab("dowrapal","Day of Wrath",50,[st("sdowrapa")],None,P["dowcd"],"self",gcd=0,tags=["cooldown"]),
       ab("llighpal","Last Light",60,[st("sllighpa","target")],M(5),P['llcd']),
       # Defender
       ab("tauntpal","Taunt",10,[{"type":"taunt","affects":"target","duration":4}],None,8,range=75,gcd=0,tags=["taunt"]),
       ab("swdefpal","Sweeping Light",10,[{"type":"damage","affects":"enemies","around":"target","radius":10,**SM,**SC,"amount":{"attackPower":P['dsweep']},"school":"holy"},{"type":"status","affects":"enemies","around":"target","radius":10,**SM,**SC,"status":"sslowxpa"}],M(4),P['dsweepcd'],replaces="sweeppal"),
       ab("rushipal","Rush In",20,[{"type":"move","affects":"self","kind":"charge"},st("sopenxpa")]+([dmg(P['rushap'])] if P['rushap'] else []),None,20,range=75,tags=["movement"]),
       ab("rshldpal","Raised Shield",24,[st("srshldpa")],W(P["rscost"]),P["rscd"],"self",gcd=0,requires=sh,tags=["defense"],**({"charges":P["rsch"]} if P["rsch"]>1 else {})),
       ab("unbrkpal","Unbroken",30,[st("sunbrkpa")]+([wrath(P["unbwr"])] if P["unbwr"] else []),None,P["unbcd"],"self",gcd=0,tags=["defense"])]
    for x in A:
        if P['amul'] and x["id"] in ("smitepal","sweeppal","ringxpal","llighpal","fervrpal"): x["levelCurve"]=P['amul']
        if P['dmul'] and x["id"] in ("swdefpal",): x["levelCurve"]=P['dmul']
    aven=["smitepal","fervrpal","sweeppal","outpopal","ringxpal","sentnpal","dowrapal","llighpal"]
    defe=["tauntpal","swdefpal","rushipal","rshldpal"] 
    buff=lambda id,n,e,d,**k:{"id":id,"name":n,"kind":k.pop("kind","buff"),"effects":e,"duration":d,**k}
    mod=lambda ids,ch,**k:{"type":"modify","abilities":ids,"change":ch,**k}
    WS=((1,{"not":{"status":"tsteadpa","on":"self"}}),(P['steadyx'],{"status":"tsteadpa","on":"self"}))
    S=[{"id":"savenmpa","name":"Avenger","kind":"hidden","effects":[mod(["smitepal"],"critChance",add=P['smitecrit'])]+([mod(["rblowpal"],"cooldown",set=P['arbcd'])] if P['arbcd']>=0 else [])+([mod(["rblowpal"],"damage",multiply=P['arbx'])] if P['arbx']!=1 else [])+([mod(["rblowpal"],"cost",resource="wrath",set=P['arbcost'])] if P['arbcost'] else [])},
       {"id":"sdefenpa","name":"Defender","kind":"hidden","effects":[{"type":"stat","stat":"maxHealth","multiply":1.1}]},
       {"id":"swrathpa","name":"Wrath","kind":"hidden","effects":[e for k,w in WS for e in (
          {"type":"trigger","on":"dealDamage","hit":"auto","chance":P['wswing']*k,"pseudoRandom":True,"effect":wrath(1),"when":[w]},
          {"type":"trigger","on":"takeDamage","hit":"direct","chance":P['whit']*k,"pseudoRandom":True,"effect":wrath(1),"when":[w]},
          {"type":"trigger","on":"crit","chance":P['wcrit']*k,"pseudoRandom":True,"effect":wrath(1),"when":[{"anyOf":[{"not":{"status":"swcr18pa","on":"self"}},{"not":{"status":"savenmpa","on":"self"}}]},w]})]},
       {"id":"swcr18pa","name":"Crits give wrath more often","kind":"hidden","effects":[
          {"type":"trigger","on":"crit","chance":P['wcrit18']*k,"pseudoRandom":True,"effect":wrath(1),"when":[{"status":"savenmpa","on":"self"},w]} for k,w in ((1,{"not":{"status":"tsteadpa","on":"self"}}),(P['steadyx'],{"status":"tsteadpa","on":"self"}))]},
       {"id":"sdblokpa","name":"Shield practice","kind":"hidden","effects":[{"type":"stat","stat":"block","add":P['dblock'],"when":[{"status":"sdefenpa","on":"self"}]}]},
       ({"id":"smastxpa","name":"Devotion","kind":"hidden","effects":[
          {"type":"trigger","on":"spend","resource":"wrath","effect":{"type":"status","affects":"self","status":"smavstpa"},"when":[{"status":"savenmpa","on":"self"}]},
          {"type":"trigger","on":"spend","resource":"wrath","abilities":["rblowpal"],"effect":{"type":"status","affects":"self","status":"smavstpa"},"when":[{"status":"savenmpa","on":"self"}]},
          {"type":"stat","stat":"damageTaken","multiply":1,"mastery":-P["mdt"],"when":[{"status":"sdefenpa","on":"self"},{"anyOf":[{"status":"srshldpa","on":"self"},{"status":"sreadypa","on":"self"}]}]},
          ({"type":"modify","tag":"strike","change":"damage","multiply":1,"mastery":P["mth"]} if P["mthdmg"] else {"type":"stat","stat":"threat","multiply":1,"mastery":P["mth"]}) | {"when":[{"status":"sdefenpa","on":"self"},{"anyOf":[{"status":"srshldpa","on":"self"},{"status":"sreadypa","on":"self"}]}]}]} if P["newmast"] else
       {"id":"smastxpa","name":"Devotion","kind":"hidden","effects":[{"type":"modify","tag":"strike","change":"damage","multiply":1,"mastery":1}]}),
       buff("srenewpa","Renewal",[{"type":"periodic","every":1,"does":"heal","amount":{"maxHealth":.025}}],6),
       buff("sfervrpa","Fervor",[{"type":"trigger","on":"dealDamage","hit":"direct","cooldown":.2,"effect":dmg(P['ferv'])}],P['fervd']),
       buff("soutpopa","Outpouring",[mod(["smitepal"],"charges",add=P["outpch"]),{"type":"trigger","on":"statusEnds","effect":{"type":"cooldown","affects":"self","abilities":["smitepal"],"charges":P["outpch"]}}] if P["outpch"] else [mod(["smitepal"],"cooldown",set=0)],P["outpd"]),
       buff("sdowrapa","Day of Wrath",[mod(["rblowpal"],"cost",resource="wrath",set=P["dowcost"])]+([mod(["rblowpal"],"damage",multiply=P["dowx"])] if P["dowx"]!=1 else []) if P["dowfree"] else [mod(["rblowpal"],"cooldown",set=0)],P["dowd"]),
       buff("ssentnpa","Sentence",[{"type":"stat","stat":"damageTaken","multiply":P['sent']}],P['sentd'],kind="debuff"),
       buff("sllighpa","Last Light",[{"type":"periodic","every":1,"does":"damage","school":"holy","amount":{"attackPower":P['ll']}}],8,kind="debuff"),
       buff("sslowxpa","Slowed",[{"type":"stat","stat":"movementSpeed","multiply":.7}],6,kind="debuff"),
       buff("srshldpa","Raised Shield",[{"type":"stat","stat":"block","add":P['rshield']},{"type":"trigger","on":"block","effect":dmg(P['retri'])}],P['rshieldd']),
       buff("sopenxpa","Rushing In",[{"type":"stat","stat":"threat","multiply":P['dopen']}],5),
       buff("sunbrkpa","Unbroken",[{"type":"stat","stat":"damageTaken","multiply":P["unbx"]}],P["unbdur"])]
    prev=1
    for i,(l,m) in enumerate(P['pdt']):
        S.append({"id":f"sdtk{i}xpa","name":"Defender toughness","kind":"hidden","effects":[{"type":"stat","stat":"damageTaken","multiply":m/prev,"when":[{"status":"sdefenpa","on":"self"}]}]}); prev=m
    prev=1
    for i,(l,m) in enumerate(P['dranks']):
        S.append({"id":f"sdmg{i}xpa","name":"Defender might","kind":"hidden","effects":[mod(["hstrkpal","rblowpal","swdefpal","rushipal"],"damage",multiply=m/prev,when=[{"status":"sdefenpa","on":"self"}])]}); prev=m
    prev=1
    for i,(l,m) in enumerate(P['pthreat']):
        S.append({"id":f"sthr{i}xpa","name":"Defender threat","kind":"hidden","effects":[{"type":"stat","stat":"threat","multiply":m/prev,"when":[{"status":"sdefenpa","on":"self"}]}]}); prev=m
    trig=lambda on,eff,**k:{"type":"trigger","on":on,"effect":eff,**k}
    heal=lambda n:{"type":"heal","affects":"self","amount":{"maxHealth":n}}
    has=lambda x:{"status":x,"on":"self"}
    A.append(ab("wfillpal","Full wrath (sim only)",1,[wrath(6)],None,0,"self",gcd=0,tags=["utility"]))
    A.append(ab("onelipal","One Light",55,[st("soutpopa"),st("sdowrapa")],None,P['onecd'],"self",gcd=0,tags=["cooldown"]))
    S+=[buff("sstsenpa","Standing Sentence",[{"type":"stat","stat":"damageTaken","multiply":P['stsent']}],P['stdur'],kind="debuff"),
        buff("smendapa","Self-Mending",[{"type":"periodic","every":1,"does":"heal","amount":{"maxHealth":.025}},
             trig("statusGained",{"type":"resource","affects":"self","resource":"wrath","amount":-1},statuses=["smendapa"])],6),
        buff("sreadypa","Raised Shield",[{"type":"stat","stat":"block","add":P['rshield']},trig("block",dmg(P['retri'])),
             trig("statusGained",{"type":"resource","affects":"self","resource":"wrath","amount":-P['rdycost']},statuses=["sreadypa"])],(P['rdyd'] or P['rshieldd']))]
    ready={"resource":"wrath","full":True}
    T={"15":[("tbedgepa","Bright Edge",[trig("crit",{"type":"cooldown","affects":"self","abilities":["smitepal"],"reset":True},abilities=["hstrkpal"],**({"chance":P['bedge']} if P['bedge']<1 else {}))]+([trig("crit",{"type":"cooldown","affects":"self","abilities":["smitepal"],"reset":True},abilities=["sweeppal"],chance=P['bedgesw'])] if P['bedgesw'] else []),"avenger"),
             ("tdeepwpa","Deep Wrath",[{"type":"stat","stat":"resourceMax","resource":"wrath","add":P['deepw']}]+([trig("dealDamage",wrath(1),hit="auto",chance=P['wswing']*P['deepgain'],pseudoRandom=True)] if P['deepgain'] else []),""),
             ("tsteadpa","Steady Wrath",[trig("cast",wrath(1),abilities=["hstrkpal"],every=P['steadyn'],**({"when":[{"not":has("stsw0xpa")}]} if P["t15ranks"].get("tsteadpa") else {}))],""),
             ("twidelpa","Wide Light",[trig("dealDamage",wrath(1),abilities=["swdefpal"],chance=P['widel'],pseudoRandom=True)],"defender")],
       "25":[("tqmercpa","Quick Mercy",[{"type":"none"}],""),
             ("thlighpa","Healing Light",[trig("dealDamage",heal(P['hlight']),abilities=["smitepal"],when=[has("srenewpa")])],"avenger"),
             ("theldlpa","Held Light",[trig("block",heal(P['held']),when=[has("srenewpa")])],"defender"),
             ("tsmendpa","Self-Mending",[trig("healthBelow",st("smendapa"),threshold=50,when=[{"resource":"wrath","above":.5},{"not":has("smendapa")},{"not":has("srenewpa")}])],"")],
       "45":[("tshsenpa","Shared Sentence",[{"type":"modify","abilities":["sentnpal"],"addEffects":[{"type":"damage","affects":"enemies","around":"target","radius":10,**SC,"exceptTarget":True,"amount":{"attackPower":P['shared']},"school":"holy"}]}],"avenger"),
             ("tlgsenpa","Long Sentence",[{"type":"modify","abilities":["smitepal"],"addEffects":[{"type":"extend","affects":"target","status":"ssentnpa","seconds":P['longs'],"maxShare":P['longmax']}]}],"avenger"),
             ("tstsenpa","Standing Sentence",[{"type":"modify","abilities":["smitepal"],"addEffects":[st("sstsenpa","target")]}],"avenger"),
             ("tretlipa","Returned Light",[trig("block",heal(P['retl']),when=[has("srshldpa")])],"defender"),
             ("tlguarpa","Long Guard",[{"type":"modify","abilities":["rshldpal"],"spendsUpTo":P['lguardup'],"addEffects":[{"type":"extend","affects":"self","status":"srshldpa","perSpent":P['lguard']}]}],"defender"),
             ("trdyshpa","Ready Shield",[trig("dealDamage",st("sreadypa"),hit="auto",when=[ready,{"not":has("srshldpa")},{"not":has("sreadypa")}]),
                                         trig("takeDamage",st("sreadypa"),hit="direct",when=[ready,{"not":has("srshldpa")},{"not":has("sreadypa")}])],"defender")],
       "55":[("tlgdaypa","Long Day",[trig("crit",{"type":"extend","affects":"self","status":"sdowrapa","seconds":P['longday'],"maxShare":P['longdaymax']},when=[has("sdowrapa")])],"avenger"),
             ("tforkdpa","Forked Light",[{"type":"modify","abilities":["smitepal"],"addEffects":[{"type":"damage","affects":"enemies","around":"target","radius":15,"max":1,"exceptTarget":True,"amount":{"attackPower":P['smite']*P['forked']},"school":"holy","when":[has("soutpopa")]}]}],"avenger"),
             ("tonelipa","One Light",[{"type":"none"}],"avenger"),
             ("ttwinvpa","Twin Vows",[{"type":"none"}],"defender"),
             ("tkeptvpa","Kept Vow",[{"type":"stat","stat":"damageTaken","multiply":P['keptv']}],"defender"),
             ("tstvowpa","Standing Vow",[{"type":"none"}],"defender")]}
    for t in T.values():
        for i,n,e,sp_ in t: S.append({"id":i,"name":n,"kind":"hidden","effects":e})
    talents={k:[{"id":i,"name":n,"grants":[{"status":i}]+([{"ability":"onelipal"}] if i=="tonelipa" else [])} for i,n,e,sp_ in t] for k,t in T.items()}
    for x in A+S: x.setdefault("icon","sun"); x.setdefault("description",x["name"])
    sp=[{"id":"avenger","name":"Avenger","role":"damage","status":"savenmpa","abilities":aven},
        {"id":"defender","name":"Defender","role":"tank","status":"sdefenpa","abilities":defe,"offhands":["shield"]}]
    pas=[{"status":"swrathpa","level":1},{"status":"swcr18pa","level":18},{"status":"sdblokpa","level":18}]
    prev=1
    for i,(l,m) in enumerate(P['sweepranks']):
        S.append({"id":f"sswr{i}xpa","name":"Avenger sweep","kind":"hidden","effects":[{"type":"modify","abilities":["sweeppal"],"change":"damage","multiply":m/prev,"when":[{"status":"savenmpa","on":"self"}]}]}); prev=m
    pas+=[{"status":f"sswr{i}xpa","level":l} for i,(l,m) in enumerate(P['sweepranks'])]
    prev=1
    for i,(l,m) in enumerate(P['smiteranks']):
        S.append({"id":f"ssmr{i}xpa","name":"Avenger smite","kind":"hidden","effects":[{"type":"modify","abilities":["smitepal"],"change":"damage","multiply":m/prev,"when":[{"status":"savenmpa","on":"self"}]}]}); prev=m
    pas+=[{"status":f"ssmr{i}xpa","level":l} for i,(l,m) in enumerate(P['smiteranks'])]
    prev=1
    for i,(l,m) in enumerate(P['rushranks']):
        S.append({"id":f"srsh{i}xpa","name":"Rush In rank","kind":"hidden","effects":[{"type":"modify","abilities":["rushipal"],"change":"damage","multiply":m/prev}]}); prev=m
    pas+=[{"status":f"srsh{i}xpa","level":l} for i,(l,m) in enumerate(P['rushranks'])]
    for tid,code,ranks in [(t,c,P['t15ranks'].get(t,[])) for t,c in [("tbedgepa","tbe"),("tdeepwpa","tdw"),("tsteadpa","tsw"),("twidelpa","twl")]]:
        for i,(l,c) in enumerate(ranks):
            w=[{"status":tid,"on":"self"}]
            e={"tbe":trig("crit",{"type":"cooldown","affects":"self","abilities":["smitepal"],"reset":True},abilities=["hstrkpal"],chance=c,when=w),
               "tdw":trig("dealDamage",wrath(1),hit="auto",chance=P['wswing']*c,pseudoRandom=True,when=w),
               "tsw":trig("cast",wrath(1),abilities=["hstrkpal"],every=int(c),when=w+([{"not":{"status":f"stsw{i+1}xpa","on":"self"}}] if i+1<len(ranks) else [])),
               "twl":trig("dealDamage",wrath(1),abilities=["swdefpal"],chance=c,pseudoRandom=True,when=w)}[code]
            S.append({"id":f"s{code}{i}xpa","name":"Talent rank","kind":"hidden","effects":[e]}); pas.append({"status":f"s{code}{i}xpa","level":l})
    if P["newmast"]:
        S.append({"id":"smavstpa","name":"Devotion","kind":"buff","duration":20,"maxStacks":8,"consumedBy":{"abilities":["smitepal","hstrkpal"]},
                  "effects":[{"type":"modify","abilities":["smitepal","hstrkpal"],"change":"damage","multiply":1,"mastery":P["mav"]}]+[{"type":"modify","abilities":["smitepal","hstrkpal"],"change":"damage","multiply":1,"mastery":x,"when":[{"status":f"smvr{i}xpa","on":"self"}]} for i,(l,x) in enumerate(P["mavranks"])]})
        S+=[{"id":f"smvr{i}xpa","name":"Devotion rank","kind":"hidden","effects":[]} for i,(l,x) in enumerate(P["mavranks"])]; pas+=[{"status":f"smvr{i}xpa","level":l} for i,(l,x) in enumerate(P["mavranks"])]
    if P['smitech2']:
        S.append({"id":"ssmc2xpa","name":"Second Smite charge","kind":"hidden","effects":[mod(["smitepal"],"charges",add=1)]})
        pas.append({"status":"ssmc2xpa","level":P['smitech2']})
    pas+=[{"status":f"sthr{i}xpa","level":l} for i,(l,m) in enumerate(P['pthreat'])]+[{"status":f"sdtk{i}xpa","level":l} for i,(l,m) in enumerate(P['pdt'])]+[{"status":f"sdmg{i}xpa","level":l} for i,(l,m) in enumerate(P['dranks'])]
    return {"id":"paladin","name":"Paladin","description":"Draft.","colors":{"major":"#d0b040","minor":"#f0e0a0"},
      "primaryStats":["strength"],"resources":[{"key":"mana","name":"Mana","kind":"mana","color":"#5a7fd8"},{"key":"wrath","name":"Wrath","kind":"points","color":"#f0c040","max":4}],
      "armor":[{"type":"chain","level":1},{"type":"plate","level":40}],"weapons":["greatsword","greataxe","maul","sword","axe","mace"],"offhands":[],
      "levelCurve":P["curve"],"autoAttackCurve":[[l,P["auto"]/c] for l,c in P["curve"]],"startingGear":{"weapon":"greatsword"},
      "abilities":A,"statuses":S,"specializations":sp,"talents":talents,"passives":pas,"mastery":{"name":"Devotion","status":"smastxpa"}}
def u(a,c=None): return {"use":a,"if":c} if c else {"use":a}
def G(l):
    out=[]
    for a in l:
        a=list(a) if isinstance(a,list) else [a]
        g={"sentnpal":"!has(tstsenpa)","dowrapal":"!has(tonelipa)","outpopal":"!has(tonelipa)","renewpal":"!has(tsmendpa)","rshldpal":"!has(trdyshpa)"}.get(a[0])
        if a[0] in("dowrapal","outpopal"): out.append(["onelipal","has(tonelipa)"])
        if g: a=[a[0],(a[1]+" && "+g) if len(a)>1 else g]
        out.append(a)
    return out
def rots():
    R={"avenger":{
        "lean":["dowrapal","outpopal",["renewpal","health < 50"],"hstrkpal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"],
        "trim":["dowrapal","outpopal",["renewpal","health < 50"],"hstrkpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"],
        "full":["dowrapal","outpopal",["renewpal","health < 50"],"llighpal","sentnpal","hstrkpal",["rblowpal","has(sdowrapa) && !has(tlgdaypa)"],"smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"],
        "solo":[["renewpal","health < 50"]]+(["llighpal"] if P["sololl"] else [])+["sentnpal","hstrkpal",["rblowpal","has(sdowrapa) && !has(tlgdaypa)"],"smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","ringxpal","sweeppal"],
        "pack":["dowrapal","outpopal",["renewpal","health < 50"],"llighpal","sentnpal","sweeppal","ringxpal","smitepal",["fervrpal","!has(sfervrpa)"],"rblowpal","hstrkpal"]},
       "defender":{
        "lean":[["renewpal","health < 50"],"rblowpal","swdefpal","hstrkpal"] ,
        "trim":[["renewpal","health < 50"],["rshldpal","!has(srshldpa)"],"swdefpal","hstrkpal","rblowpal"] ,
        "full":["unbrkpal",["renewpal","health < 50"],["rshldpal","!has(srshldpa)"],"swdefpal","hstrkpal","rblowpal"] ,
        "solo":[["renewpal","health < 50"],"rblowpal","swdefpal","hstrkpal"]}}
    if P['extra']: R["avenger"].update(json.load(open(P['extra'])))
    if P['dextra']: R["defender"].update(json.load(open(P['dextra'])))
    out=[]
    for spec,rs in R.items():
        for n,l in [("full",rs.pop("full"))]+list(rs.items()):
            seen=set(); l=[a for a in G(l) if not (a[0]=="onelipal" and (a[0] in seen or seen.add(a[0])))]
            out.append({"name":n,"spec":spec,"for":"damage" if spec=="avenger" else "tanking","lists":{"main":[u(*a) for a in l]}})
    return {"class":"stock-system:paladin","rotations":out,"focuses":[{"name":"typical","weights":{"critRating":1,"hasteRating":1}}]}
for k in("main","low"):
    d=f"{HERE}/{os.environ.get("PALDIR","pal")}/{k}/stock-system"; shutil.rmtree(f"{HERE}/{os.environ.get("PALDIR","pal")}/{k}",ignore_errors=True)
    shutil.copytree(f"{ROOT}/stock/stock-system",d)
    json.dump(build(),open(f"{d}/records/classes/paladin.json","w"),indent=1)
    os.makedirs(f"{HERE}/{os.environ.get("PALDIR","pal")}/{k}/rot/rotations"); json.dump(rots(),open(f"{HERE}/{os.environ.get("PALDIR","pal")}/{k}/rot/rotations/paladin.json","w"),indent=1)
if os.environ.get("SHIP") and not os.environ.get("PALDIR","pal").startswith("pal_b"):
    import subprocess,tempfile
    pf=f"{HERE}/pal_ship_params_{os.getpid()}.json"; json.dump(P,open(pf,"w"))
    out=f"{HERE}/pal_ship_{os.getpid()}.json"
    subprocess.run(["python3",f"{HERE}/pal_build.py",out],check=True,cwd=HERE,env=dict(os.environ,PALPARAMS=pf,PALB="pal_b_"+os.environ.get("PALDIR","pal")),stdout=subprocess.DEVNULL)
    for k in("main","low"): shutil.copy(out,f"{HERE}/{os.environ.get('PALDIR','pal')}/{k}/stock-system/records/classes/paladin.json")
    os.remove(pf); os.remove(out)
