"""Writes a draft Druid (Fang only so far) and its rotations into dru/main and dru/low copies of stock-system."""
import json,shutil,os,sys
HERE=os.path.dirname(os.path.abspath(__file__)); ROOT=os.path.join(HERE,'..','..')
P=dict(auto=.57,curve=[[10,.7],[60,.7]],
  claw=.30,cclaw=40,tear=.10,tearb=.06,ctear=35,teard=9,bite=.12,cbite=35,bo=.035,cbo=30,bod=4,
  spin=.15,cspin=45,frenzy=10,drink=60,scent=1.5,pack=.25,redm=1.6,critpt=1,
  fmul=None,emax=150,lungept=3,ambush=2.0,extra=None,
  dcl=.9,dclc=1.35,fresh=2,freshw=0,rely=.85,ripw=3,ownd=1.3,ownt=4,wide=2,leadw=.8,endf=3,endmax=6,endcd=0,endab=None,endhit=None,rot=None,spinmul=None,lmul={},frenzm=1,frenzab=["clawxdru","bitexdru"],redsh=0,redd=10,redbo=0,acap=0,spinlv=20,tearlv=10,bow=0,widex=0,autol=None,cclaw1=0,huntd=0,huntb=1,huntn=1,lunge0=0,clawpool='energy > 80 || has(sfrenzdr)',lnonet=0,pool10=100,poolrk=20,frenzd=15,packd=15,clawrk=20,bb=.5,cbb=4,bbcast=2.0,nt=.1,ntd=12,cnt=4,br=.06,brd=8,cbr=6,brcd=15,brr=8,lmulL=None,brlv=10,leanbo=1,wwbo=1,mastb=0,ltear=0,bitebo=1,lbo="points >= 5 && !target.has(sbleedru)")
if len(sys.argv)>1: P.update(json.loads(sys.argv[1]))
def dmg(c,**k): return {"type":"damage","affects":"target","amount":{"attackPower":c},**k}
def pt(n=1): return {"type":"resource","affects":"self","resource":"points","amount":n}
def st(s,to="self"): return {"type":"status","affects":to,"status":s}
def ab(id,name,level,eff,cost=None,cd=0,target="enemy",**k):
    a={"id":id,"name":name,"level":level,"target":target,"effects":eff,"tags":k.pop("tags",["strike"])}
    if target=="enemy": a.update(range=k.pop("range","melee"),school=k.pop("school","physical"))
    if cost: a["cost"]=cost
    if cd: a["cooldown"]=cd
    a.update(k); return a
E=lambda n:[{"resource":"energy","amount":n}]
FIN=lambda n:[{"resource":"points","amount":1,"all":True},{"resource":"energy","amount":n}]
def build():
    A=[ab("clawxdru","Claw",10,[dmg(P['claw']),pt()],E(P['cclaw'])),
       ab("tearxdru","Tear",P["tearlv"],[{**pt(P['fresh']),"when":[{"status":"tfreshdr","on":"self"},({"anyOf":[{"not":{"status":"steardru","on":"target"}},{"status":"steardru","on":"target","endsWithin":P['freshw']}]} if P['freshw'] else {"not":{"status":"steardru","on":"target"}}),*([] if P['freshw'] else [{"not":{"status":"sbleedru","on":"target"}}])]},dmg(P['tear']),st("steardru","target"),st("stjustdr"),pt()],E(P['ctear'])),
       ab("bitexdru","Bite",10,[{"type":"damage","affects":"target","amount":{"perSpent":{"attackPower":P['bite']}}}]+([{"type":"damage","affects":"target","amount":{"perSpent":{"attackPower":P['bite']*(P['bitebo']-1)}},"when":[{"anyOf":[{"status":"sbleedru","on":"target"},{"status":"sowndrux","on":"target"}]}]}] if P['bitebo']!=1 else []),FIN(P['cbite']),tags=["strike","finisher"]),
       ab("lungedru","Lunge",12,[{"type":"move","affects":"self","kind":"charge"}]+([{**pt(P['lunge0']),"when":[{"not":{"stealthed":True}}]}] if P['lunge0'] else [])+[{**pt(P["lungept"]),"when":[{"stealthed":True}]},{**dmg(P["ambush"]),"when":[{"stealthed":True}]}],None,15,range=75,tags=["movement"]),
       ab("bleeddru","Bleed Out",16,[{"type":"status","affects":"target","status":"sbleedru","duration":0,"durationPerSpent":P['bod']}]+([{"type":"status","affects":"enemies","around":"target","exceptTarget":True,"radius":8,"max":P['bow'],"status":"sbleedru","duration":0,"durationPerSpent":P['bod']}] if P['bow'] else []),FIN(P['cbo']),tags=["strike","finisher"]),
       ab("spinxdru","Ripping Spin",P["spinlv"],[{"type":"damage","affects":"enemies","radius":10,"amount":{"attackPower":P['spin']},**({"softCap":P['acap']} if P['acap'] else {})},pt()],E(P['cspin'])),
       ab("frenzdru","Frenzy",24,[st("sfrenzdr")],None,120,"self",gcd=0,tags=["cooldown"]),
       ab("drinkdru","Drink Deep",26,[{"type":"resource","affects":"self","resource":"energy","amount":P['drink']}],None,120,"self",gcd=0,tags=["cooldown"]),
       ab("scentdru","Blood Scent",40,[st("sscentdr","target")],E(20),30),
       ab("packxdru","Call the Pack",50,[st("spackxdr","target")],None,120,gcd=0,tags=["cooldown"]),
       ab("poolxdru","Sim: full pool",1,[{"type":"resource","affects":"self","resource":"energy","amount":P["emax"]}],None,0,"self",gcd=0,tags=["utility"]),
       ab("redmndru","Red Moon",60,[st("sredmndr")],None,120,"self",gcd=0,tags=["cooldown"])]
    if P['cclaw1']: A[0]["cost"]=E(P['cclaw1'])
    M=lambda n:[{"resource":"mana","percent":n}]
    def sp(id,name,level,eff,cost,cd=0,**k):
        a={"id":id,"name":name,"level":level,"target":"enemy","effects":eff,"tags":["spell"],"range":120,"school":"nature","cost":cost}
        if cd: a["cooldown"]=cd
        if P['lmulL']: a["levelCurve"]=P['lmulL']
        a.update(k); return a
    L=[sp("briarxdr","Briar Bolt",1,[dmg(P['bb'])],M(P['cbb']),castTime=P['bbcast']),
       sp("nettlxdr","Nettle",2,[st("snettldr","target")],M(P['cnt'])),
       sp("brambldr","Bramble Patch",P['brlv'],[{"type":"status","affects":"enemies","around":"target","radius":P['brr'],"max":5,"status":"sbrambdr"}],M(P['cbr']),P['brcd'])]
    for x in L:
        for e in x["effects"]:
            if e.get("affects")=="target" and e["type"]=="damage": e["school"]="nature"
    A+=L
    for x in A:
        if P['fmul'] and x["id"] in ("clawxdru","tearxdru","bitexdru","bleeddru","spinxdru"): x["levelCurve"]=P['fmul']
        if P['fmul'] and P['spinmul'] and x["id"]=="spinxdru": x["levelCurve"]=[[l,v*dict(P['spinmul']).get(l,1)] for l,v in P['fmul']]
        if P['fmul'] and x["id"] in P['lmul']: x["levelCurve"]=[[l,v*dict(P['lmul'][x["id"]]).get(l,1)] for l,v in P['fmul']]
    fang=[x["id"] for x in A]
    mod=lambda ids,ch,**k:{"type":"modify","abilities":ids,"change":ch,**k}
    trig=lambda on,eff,**k:{"type":"trigger","on":on,"effect":eff,**k}
    T={"15":[("tdclawdr","Double Claw",[{"type":"modify","abilities":["clawxdru"],"addEffects":[dmg(P['claw']),pt()]},mod(["clawxdru"],"damage",multiply=P['dcl']),mod(["clawxdru"],"cost",resource="energy",multiply=P['dclc'])]),
             ("tfreshdr","Fresh Wound",[{"type":"none"}]),
             ("trelydru","Reliability",[{"type":"modify","abilities":["clawxdru"],"addEffects":[{"type":"extend","affects":"target","status":"steardru","refresh":True}]},mod(["clawxdru"],"damage",multiply=P['rely'])])],
       "25":[("tfedxxdr","Fed",[{"type":"none"}]),("tshelldr","Deep Shell",[{"type":"none"}]),("tbmealdr","Blood Meal",[{"type":"none"}])],
       "45":[("twidewdr","Wide Wounds",([{"type":"modify","abilities":["spinxdru"],"addEffects":[{"type":"extend","affects":"enemies","radius":10,"status":"sbleedru","seconds":P['widex']}]}] if P['widex'] else [{"type":"modify","abilities":["tearxdru"],"addEffects":[{"type":"status","affects":"enemies","around":"target","exceptTarget":True,"radius":8,"max":P['wide'],"status":"steardru"}]}])+([] if P['bow'] or not P['wwbo'] else [{"type":"modify","abilities":["bleeddru"],"addEffects":[{"type":"status","affects":"enemies","radius":8,"max":P['wide'],"status":"sbleedru","duration":0,"durationPerSpent":P['bod']}]}])),
             ("tripwddr","Rip Wide",[{"type":"modify","abilities":["bitexdru"],"addEffects":[{"type":"extend","affects":"target","status":"sbleedru","perSpent":P['ripw']}]}]),
             ("towndru","One Wound",[{"type":"modify","abilities":["bitexdru"],"addEffects":[{"type":"status","affects":"target","status":"sowndrux","duration":0,"durationPerSpent":P['ownt']}]}])],
       "55":[("tleadwdr","Lead Wolf",[trig("cast",{**dmg(P['leadw']),"when":[{"status":"spackxdr","on":"target"}]},abilities=["bitexdru","bleeddru"])]),
             ("tendfdr","Endless Frenzy",[trig("crit",{"type":"extend","affects":"self","status":"sfrenzdr","seconds":P['endf'],"maxShare":P['endmax']},**({"cooldown":P['endcd']} if P['endcd'] else {}),**({"abilities":P['endab']} if P['endab'] else {}),**({"hit":P['endhit']} if P['endhit'] else {}))]),
             ("thuntdr","Hunt as One",[{"type":"modify","abilities":["packxdru"],"addEffects":[{**st("sfrenzdr"),**({"duration":P['huntd']} if P['huntd'] else {})}]+([{"type":"status","affects":"enemies","around":"target","radius":8,"max":P['huntn'],"status":"shuntbdr","duration":P['huntd'] or 15} if P['huntn']>1 else {"type":"status","affects":"target","status":"shuntbdr","duration":P['huntd'] or 15}] if P['huntb']!=1 else [])}])]}
    buff=lambda id,n,e,d,**k:{"id":id,"name":n,"kind":k.pop("kind","buff"),"effects":e,"duration":d,**k}
    bleed=lambda c:{"type":"periodic","every":2,"does":"damage","category":"bleed","school":"physical","amount":{"attackPower":c}}
    S=[{"id":"sfangxdr","name":"Fang","kind":"hidden","effects":[{"type":"none"}]},
       {"id":"scritpdr","name":"Crits build a point","kind":"hidden","effects":[{"type":"trigger","on":"crit","abilities":["clawxdru","tearxdru","spinxdru"],"effect":pt(P['critpt'])}]},
       {"id":"smastxdr","name":"Wild Heart","kind":"hidden","effects":([{"type":"stat","stat":"damageDone","categories":["bleed"],"mastery":P['mastb']}] if P['mastb'] else [{"type":"modify","tag":"strike","change":"damage","multiply":1,"mastery":1}])},
       buff("steardru","Tear",[bleed(P['tearb']),{"type":"stat","stat":"movementSpeed","multiply":.7}],P['teard'],kind="debuff"),
       buff("sbleedru","Bleed Out",[bleed(P['bo'])],0,kind="debuff"),
       buff("sfrenzdr","Frenzy",[{"type":"stat","stat":"resourceRegen","resource":"energy","add":P['frenzy']}]+([{"type":"modify","abilities":P["frenzab"],"change":"damage","multiply":P["frenzm"]}] if P['frenzm']!=1 else []),P['frenzd']),
       buff("sscentdr","Blood Scent",[{"type":"stat","stat":"damageTaken","multiply":P['scent'],"categories":["bleed"]}],10,kind="debuff"),
       buff("spackxdr","Call the Pack",[{"type":"periodic","every":1,"does":"damage","school":"physical","amount":{"attackPower":P['pack']}}],P['packd'],kind="debuff"),
       {"id":"spool1dr","name":"Deeper Lungs","kind":"hidden","effects":[{"type":"stat","stat":"resourceMax","resource":"energy","add":25}]},
       {"id":"spool2dr","name":"Deepest Lungs","kind":"hidden","effects":[{"type":"stat","stat":"resourceMax","resource":"energy","add":25}]},
       buff("stjustdr","Just used Tear",[{"type":"none"}],2,kind="hidden"),
       buff("sowndrux","One Wound",[bleed(P['bo']*P['ownd'])],0,kind="debuff"),
       buff("shuntbdr","Hunt as One",[{"type":"stat","stat":"damageTaken","multiply":P['huntb'],"categories":["bleed"]}],40,kind="debuff"),
       buff("snettldr","Nettle",[{"type":"periodic","every":2,"does":"damage","school":"nature","amount":{"attackPower":P['nt']}}],P['ntd'],kind="debuff"),
       buff("sbrambdr","Bramble Patch",[{"type":"periodic","every":1,"does":"damage","school":"nature","amount":{"attackPower":P['br']}},{"type":"stat","stat":"movementSpeed","multiply":.6}],P['brd'],kind="debuff"),
       {"id":"sclawrdr","name":"Claw, later ranks","kind":"hidden","effects":[{"type":"modify","abilities":["clawxdru"],"change":"cost","resource":"energy","multiply":P['cclaw']/P['cclaw1'] if P['cclaw1'] else 1}]},
       {"id":"spool0dr","name":"Small lungs","kind":"hidden","effects":[{"type":"stat","stat":"resourceMax","resource":"energy","add":P['pool10']-100}]},
       {"id":"spoolbdr","name":"Lungs grow","kind":"hidden","effects":[{"type":"stat","stat":"resourceMax","resource":"energy","add":100-P['pool10']}]},
       {"id":"slifexdr","name":"Life","kind":"hidden","effects":[{"type":"none"}]},
       buff("sredmndr","Red Moon",[{"type":"modify","tag":"finisher","change":"damage","multiply":P['redm']}]
         +([{"type":"modify","abilities":["bitexdru"],"overrides":{"extraTargets":({"max":0,"softCap":P['acap']-1} if P['acap'] else {"max":4}) | {"radius":8,"share":P['redsh']}}}] if P['redsh'] else [])
         +([{"type":"modify","abilities":["bleeddru"],"addEffects":[{"type":"status","affects":"enemies","radius":8,"max":4,"status":"sbleedru","duration":0,"durationPerSpent":P['bod']}]}] if P['redbo'] else []),P['redd'])]
    for t in T.values():
        for i,n,e in t: S.append({"id":i,"name":n,"kind":"hidden","effects":e})
    talents={k:[{"id":i,"name":n,"grants":[{"status":i}]} for i,n,e in t] for k,t in T.items()}
    for x in A+S: x.setdefault("icon","wolf-head"); x.setdefault("description",x["name"])
    sp=[{"id":"fang","name":"Fang","role":"damage","status":"sfangxdr","abilities":[x for x in fang if x not in ("briarxdr","nettlxdr","brambldr")]},
        {"id":"life","name":"Life","role":"healer","status":"slifexdr","abilities":["briarxdr","nettlxdr","brambldr"]}]
    return {"id":"druid","name":"Druid","description":"Draft.","colors":{"major":"#408040","minor":"#c0e0a0"},
      "primaryStats":["agility"],"resources":[{"key":"mana","name":"Mana","kind":"mana","color":"#5a7fd8"},
        {"key":"energy","name":"Energy","kind":"energy","color":"#e0d040","specializations":["fang"]},
        {"key":"points","name":"Points","kind":"points","color":"#e04040","max":5,"specializations":["fang"]}],
      "armor":[{"type":"leather","level":1}],"weapons":["staff","mace","dagger"],"offhands":[],
      "levelCurve":P["curve"],"autoAttackCurve":([[l,P["auto"]*m/.7] for l,m in P["autol"]] if P["autol"] else [[l,P["auto"]/c] for l,c in P["curve"]]),"startingGear":{"weapon":"staff"},
      "abilities":A,"statuses":S,"specializations":sp,"talents":talents,"passives":([{"status":"sclawrdr","level":P['clawrk']}] if P['cclaw1'] else [])+([{"status":"spool0dr","level":1},{"status":"spoolbdr","level":P['poolrk']}] if P['pool10']!=100 else [])+[{"status":"scritpdr","level":18},{"status":"spool1dr","level":40},{"status":"spool2dr","level":60}],"mastery":{"name":"Wild Heart","status":"smastxdr"}}
def u(a,c=None): return {"use":a,"if":c} if c else {"use":a}
def rots():
    tear=["tearxdru","target.refreshable(steardru) && points < 5"]
    bo=["bleeddru","points >= 5 && target.refreshable(sbleedru)"]
    bite=["bitexdru","points >= 5"]
    lbo=["bleeddru",P["lbo"]]
    ltear=["tearxdru","target.refreshable(steardru)"] if P['ltear'] else tear
    R={"lean":["redmndru","packxdru","frenzdru",ltear]+([lbo] if P['leanbo'] else [])+[bite,"spinxdru","clawxdru"],
       "trim":["redmndru","packxdru","frenzdru",["drinkdru","energy < 30"],bo,tear,bite,"clawxdru"],
       "full":["redmndru","packxdru","frenzdru",["drinkdru","energy < 30"],["lungedru","time < 1"],["scentdru","target.has(sbleedru) || target.has(sowndrux)"],bo,tear,bite,["clawxdru",P['clawpool']] if P['clawpool'] else "clawxdru"],
       "solo":[["lungedru","time < 1"],tear,bite,"clawxdru"]}
    rt=P['rot'] or ""
    for k in ("lean","trim","full"):
        L=R[k]
        if "rely" in rt: L[:]=[["tearxdru","!target.has(steardru) && points < 5"] if x in (tear,ltear) else x for x in L]
        if "fresh" in rt: L[:]=[["tearxdru","!target.has(steardru) && !target.has(sbleedru) && points < 2"] if x==tear else x for x in L]
        if "rip" in rt: L[:]=[["bleeddru","points >= 5 && (!target.has(sbleedru) || (!has(tripwddr) && target.refreshable(sbleedru)))"] if x==bo else x for x in L]
        if "own" in rt: L[:]=[x for x in L if x!=bo and x!=lbo]
        if "hunt" in rt: L[:]=[x for x in L if x!="frenzdru"]
    if P.get('pk'):
        for k in ("lean","trim","full"): R[k][:]=[("spinxdru" if x=="clawxdru" else x) for x in R[k] if not (x=="spinxdru")]
    if P['extra']: R.update(json.load(open(P['extra'])))
    out=[]
    for n,l in [("full",R.pop("full"))]+list(R.items()):
        out.append({"name":n,"spec":"fang","for":"damage","lists":{"main":[u(*a) if isinstance(a,list) else u(a) for a in l]}})
    out.append({"name":"lsolo","spec":"life","for":"damage","lists":{"main":[u(a) if isinstance(a,str) else u(*a) for a in [["brambldr"]]+([] if P['lnonet'] else [["nettlxdr","target.refreshable(snettldr)"]])+[["briarxdr"]]]}})
    return {"class":"stock-system:druid","rotations":out,"focuses":[{"name":"typical","weights":{"critRating":1,"hasteRating":1}}]}
for k in("main","low"):
    d=f"{HERE}/dru/{k}/stock-system"; shutil.rmtree(f"{HERE}/dru/{k}",ignore_errors=True)
    shutil.copytree(f"{ROOT}/stock/stock-system",d)
    json.dump(build(),open(f"{d}/records/classes/druid.json","w"),indent=1)
    os.makedirs(f"{HERE}/dru/{k}/rot/rotations"); json.dump(rots(),open(f"{HERE}/dru/{k}/rot/rotations/druid.json","w"),indent=1)

if os.environ.get("SHIP"):
    # Measure the record as it ships: dru_pkg.py's record (kept sim-only full-pool helper), its ids in the rotations.
    import subprocess
    m=f"{HERE}/dru/main/stock-system/records/classes/druid.json"
    subprocess.run(["python3",f"{HERE}/dru_pkg.py",m],check=True,env={**os.environ,"DRU_SIM":"1","DRU_SRC":m})
    shutil.copy(m,f"{HERE}/dru/low/stock-system/records/classes/druid.json")
    for k in ("main","low"):
        r=f"{HERE}/dru/{k}/rot/rotations/druid.json"; t=open(r).read().replace('"clawxdru"','"scratdru"'); open(r,"w").write(t)
