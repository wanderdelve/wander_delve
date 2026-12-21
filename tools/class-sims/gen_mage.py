"""Writes a draft Mage (Elemental only so far) and its rotations into mag/main and mag/low copies of stock-system."""
import json,shutil,os,sys
HERE=os.path.dirname(os.path.abspath(__file__)); ROOT=os.path.join(HERE,'..','..')
P=dict(auto=.57,curve=[[1,1],[60,1]],emul=None,
  fb=1.0,fbburn=1.3,cfb=7,fbcast=3.0,
  fj=.35,burn=.10,burnd=12,cfj=4,joltcd=6,
  isp=.45,ispcrit=100,icen=2,cisp=4,ispcast=1.5,
  frj=.40,chilld=6,cfrj=4,shj=.45,cshj=4,
  fork=.55,forkn=2,forkshare=.7,cfork=8,forkcast=2.0,
  quake=.10,quaked=8,cquake=10,quakecd=20,
  sent=.30,sentd=15,sentcd=60,csent=8,
  storm=30,stormd=15,stormcd=120,
  bright=20,brightdmg=0,brightd=10,brightcd=180,
  btsjolt=.34,btsdmg=1,iscurve=None,btsd=20,btscd=180,
  freecrit=1,freeon=['ispearmg'],bf=1.25,kburn=.5,wild=1,brk=2,lqd=2,lqcd=10,lqt=1,sf=.5,qs=1.0,qscd=0,ssh=30,ssd=8,drop=[],bfline=0,ssline="has(sinstspm)",ssm=1,isfill=0,draw=20,drawat=15,drawd=6,drawcd=120,extra=None,shjr=0,packrot=None,btsfree=0,btsab=["fjoltmag","frjoltmg","shjoltmg"],aoen=0,btsown=0,aoecurve=None,aoeids=["quakemag","shjoltmg"],soloadd=[],bbolt=.6,cbbolt=4,bboltcast=2.5,bsnap=.4,cbsnap=3,bspray=.4,cbspray=5,bspraycd=8,bsprayn=2,bsprayheal=.03,bmul=1.0,bcurve=None,mastel=0,mastboth=0)
if len(sys.argv)>1: P.update(json.loads(sys.argv[1]))
# The user's rule: area damage hits up to 5 at full strength, past 5 each hit is scaled by sqrt(5/n).
# The engine doesn't do it yet, so a fight against aoen enemies (all in reach) scales the area buttons here.
if P['aoen']>5:
    k=(5/P['aoen'])**.5; P['quake']*=k
    if P['shjr']: P['shj']*=k
    if P['forkn']+1>5: P['fork']*=(5/min(P['aoen'],P['forkn']+1))**.5
def dmg(c,**k): return {"type":"damage","affects":"target","amount":{"spellPower":c},**k}
def st(s,to="self",**k): return {"type":"status","affects":to,"status":s,**k}
def has(s): return [{"status":s,"on":"target"}]
def hasnt(s): return [{"not":{"status":s,"on":"target"}}]
M=lambda n:[{"resource":"mana","percent":n}]
def ab(id,name,level,eff,cost=None,cd=0,target="enemy",school="fire",**k):
    a={"id":id,"name":name,"level":level,"target":target,"effects":eff,"tags":k.pop("tags",["spell"])}
    if target=="enemy": a.update(range=k.pop("range",120),school=school)
    if cost: a["cost"]=cost
    if cd: a["cooldown"]=cd
    a.update(k); return a
CORE=("fireball","fjoltmag","ispearmg","frjoltmg","shjoltmg","forkmage")
def mastery():
    # Arcana (the user, 2026-12-20): Elemental's spells do more to an enemy you've burned or chilled, and double that on one that's both.
    # Blood's part (heals over time heal more on allies under 75% health) is the record builder's.
    if not P['mastel']: return [{"type":"modify","tag":"spell","change":"damage","multiply":1,"mastery":1}]
    burned={"anyOf":[{"status":s,"on":"target"} for s in ("sburnmag","skindlmg","swildfmg")]}; chilled={"status":"schilmag","on":"target"}
    ele={"status":"selemmag","on":"self"}
    return [{"type":"stat","stat":"damageDone","multiply":1,"mastery":P['mastel'],"when":[ele,{"anyOf":[burned,chilled]}]},
            {"type":"stat","stat":"damageDone","multiply":1,"mastery":P['mastel'],"when":[ele,burned,chilled]}]
def build():
    burning=[{"anyOf":[{"status":"sburnmag","on":"target"},{"status":"skindlmg","on":"target"}]}]
    A=[ab("fireball","Fireball",10,[dmg(P['fb'],when=[{"not":burning[0]}]),dmg(P['fb']*P['fbburn'],when=burning)],M(P['cfb']),castTime=P['fbcast']),
       ab("fjoltmag","Flame Jolt",10,[dmg(P['fj']),st("sburnmag","target")],M(P['cfj']),P['joltcd'],cooldownGroup="jolt"),
       ab("ispearmg","Ice Spear",12,[dmg(P['isp'])],M(P['cisp']),castTime=P['ispcast'],school="frost"),
       ab("forkmage","Forked Bolt",10,[dmg(P['fork'])],M(P['cfork']),castTime=P['forkcast'],school="nature",extraTargets={"max":P['forkn'],"radius":30,"share":P['forkshare']}),
       ab("frjoltmg","Frost Jolt",16,[dmg(P['frj']),st("schilmag","target"),st("sicermag")],M(P['cfrj']),P['joltcd'],school="frost",cooldownGroup="jolt"),
       ab("shjoltmg","Shocking Jolt",20,([dmg(P['shj'])] if not P['shjr'] else [{"type":"damage","affects":"enemies","around":"target","radius":P['shjr'],"amount":{"spellPower":P['shj']}}])+[{"type":"interrupt","affects":"target"}],M(P['cshj']),P['joltcd'],school="nature",cooldownGroup="jolt"),
       ab("bmomentm","Bright Moment",20,[st("sbrightm")],None,P['brightcd'],"self",gcd=0,tags=["cooldown"]),
       ab("rstormmg","Rising Storm",24,[st("sstormmg")],None,P['stormcd'],"self",gcd=0,tags=["cooldown"]),
       ab("quakemag","Quake",30,[{"type":"status","affects":"enemies","around":"target","radius":15,"status":"squakemg"}],M(P['cquake']),P['quakecd'],school="nature"),
       ab("sentinmg","Fire Sentinel",36,[st("ssentimg","target")],M(P['csent']),P['sentcd']),
       ab("drawinmg","Draw In",46,[{"type":"resource","affects":"self","resource":"mana","amount":{"shareOf":{"of":"maxResource","resource":"mana","share":P['draw']/100/3}}}],None,P['drawcd'],"self",school="arcane",tags=["utility"],channel={"duration":P['drawd'],"ticks":3},
          castWhileMoving=False),
       ab("btstormm","Become the Storm",60,[st("sbtsmag")],None,P['btscd'],"self",gcd=0,tags=["cooldown"])]
    for x in A:
        if P['emul'] and x["id"] in CORE+("quakemag","sentinmg"): x["levelCurve"]=P['emul']
        if P["emul"] and P["aoecurve"] and x["id"] in P["aoeids"]:
            d=dict((l,f) for l,f in P['aoecurve']); x["levelCurve"]=[[l,round(m*d.get(l,1),4)] for l,m in P['emul']]
        if P['emul'] and P['iscurve'] and x["id"]=="ispearmg":
            import bisect
            def at(c,l):
                if l<=c[0][0]: return c[0][1]
                if l>=c[-1][0]: return c[-1][1]
                i=bisect.bisect([q[0] for q in c],l); (l0,v0),(l1,v1)=c[i-1],c[i]; return v0+(v1-v0)*(l-l0)/(l1-l0)
            x["levelCurve"]=[[l,round(m*at(P['iscurve'],l),4)] for l,m in P['emul']]
    ele=[x["id"] for x in A]
    BL=[ab("bboltmag","Bolt",1,[dmg(P['bbolt'])],M(P['cbbolt']),castTime=P['bboltcast'],school="arcane"),
        ab("bsnapmag","Snap",1,[dmg(P['bsnap'])],M(P['cbsnap']),6,school="arcane"),
        ab("bsprymag","Blood Spray",10,[dmg(P['bspray']),st("sbslowmg","target"),{"type":"heal","affects":"self","amount":{"shareOf":{"of":"casterMaxHealth","share":P['bsprayheal']}}}],M(P['cbspray']),P['bspraycd'],school="shadow",
           extraTargets={"max":P['bsprayn'],"radius":8,"share":1.0})]
    for x in BL:
        if P['emul']: x["levelCurve"]=[[l,round(m*P['bmul']*dict(P['bcurve'] or []).get(l,1),4)] for l,m in P['emul']]
    A+=BL
    buff=lambda id,n,e,d,**k:{"id":id,"name":n,"kind":k.pop("kind","buff"),"effects":e,"duration":d,**k}
    tick=lambda c,every=1,school="fire":{"type":"periodic","every":every,"does":"damage","school":school,"amount":{"spellPower":c}}
    S=[{"id":"selemmag","name":"Elemental","kind":"hidden","effects":[{"type":"none"}]},
       {"id":"sbloodmg","name":"Blood","kind":"hidden","effects":[{"type":"none"}]},
       {"id":"sbslowmg","name":"Blood Spray","kind":"debuff","effects":[{"type":"stat","stat":"movementSpeed","multiply":.7}],"duration":6},
       {"id":"smastmag","name":"Arcana","kind":"hidden","effects":mastery()},
       {"id":"sfreecrt","name":"Crits make the next spell free","kind":"hidden","effects":[{"type":"trigger","on":"crit","abilities":P['freeon'],"effect":st("sfreemag")}]},
       buff("sfreemag","Free spell",[{"type":"modify","tag":"spell","change":"cost","multiply":0}],10,consumedBy={"tag":"spell","uses":1}),
       buff("sburnmag","Burning",[tick(P['burn'],2)],P['burnd'],kind="debuff"),
       buff("sicermag","Ice Ready",[{"type":"modify","abilities":["ispearmg"],"change":"critChance","add":P['ispcrit']}],10,consumedBy={"abilities":["ispearmg"],"uses":P['icen']}),
       buff("schilmag","Chilled",[{"type":"stat","stat":"movementSpeed","multiply":.5}],P['chilld'],kind="debuff"),
       buff("squakemg","Quake",[tick(P['quake'],1,"nature"),{"type":"stat","stat":"movementSpeed","multiply":.7}],P['quaked'],kind="debuff"),
       buff("ssentimg","Fire Sentinel",[tick(P['sent'],1.5)],P['sentd'],kind="debuff"),
       buff("sstormmg","Rising Storm",[{"type":"stat","stat":"haste","add":P['storm']}],P['stormd']),
       buff("sbrightm","Bright Moment",[{"type":"stat","stat":"critChance","add":P['bright']}]+([{"type":"stat","stat":"critDamage","add":P['brightdmg']}] if P['brightdmg'] else []),P['brightd']),
       buff("sbtsmag","Become the Storm",([{"type":"modify","abilities":["fjoltmag","frjoltmg","shjoltmg"],"overrides":{"cooldownGroup":""}}] if P['btsown'] else [{"type":"modify","abilities":P["btsab"],"change":"cooldown","multiply":P['btsjolt']}])+([{"type":"modify","abilities":P["btsab"],"change":"damage","multiply":P['btsdmg']}] if P['btsdmg']!=1 else [])+([{"type":"modify","abilities":P["btsab"],"change":"cost","multiply":0}] if P['btsfree'] else []),P['btsd'])]
    mod=lambda ids,ch,**k:{"type":"modify","abilities":ids,"change":ch,**k}
    trig=lambda on,eff,**k:{"type":"trigger","on":on,"effect":eff,**k}
    selfhas=lambda s:[{"status":s,"on":"self"}]
    fork=lambda n:{"max":n,"radius":30,"share":P['forkshare']}
    S+=[buff("sbficemg","Back and Forth: ice",[mod(["ispearmg"],"damage",multiply=P['bf'])],15,consumedBy={"abilities":["ispearmg"],"uses":1}),
        buff("sbffirmg","Back and Forth: fire",[mod(["fireball"],"damage",multiply=P['bf'])],15,consumedBy={"abilities":["fireball"],"uses":1}),
        buff("sinstspm","Second Spear",[mod(["ispearmg"],"castTime",set=0),mod(["ispearmg"],"damage",multiply=P["ssm"])],10,consumedBy={"abilities":["ispearmg"],"uses":1}),
        buff("skindlmg","Kindling",[tick(P['burn']*P['kburn'],2)],P['burnd'],kind="debuff"),
        buff("swildfmg","Wildfire",[tick(P['burn']*P['wild'],2)],P['burnd'],kind="debuff"),
        buff("sfjupmag","Flame Jolt lately",[{"type":"none"}],P['burnd'],kind="hidden"),
        buff("sbrkgdmg","Broken Ground",[{"type":"modify","abilities":["forkmage"],"overrides":{"extraTargets":fork(P['forkn']+P['brk'])}}],P['quaked'],kind="hidden"),
        buff("squak2mg","Quake",[tick(P["quake"]*P["lqt"],1,"nature"),{"type":"stat","stat":"movementSpeed","multiply":.7}],P['quaked']*P['lqd'],kind="debuff"),
        buff("ssstrmmg","Storm Sentinel",[{"type":"stat","stat":"haste","add":P['ssh']}],P['ssd'])]
    T={"15":[("tbackfmg","Back and Forth",[trig("cast",st("sbficemg"),abilities=["fireball"]),trig("cast",st("sbffirmg"),abilities=["ispearmg"])]),
             ("tsecspmg","Second Spear",[trig("crit",st("sinstspm"),abilities=["ispearmg"])]),
             ("tkindlmg","Kindling",[{"type":"modify","abilities":["fireball"],"addEffects":[st("skindlmg","target")]}])],
       "45":[("twildfmg","Wildfire",[trig("cast",st("sfjupmag"),abilities=["fjoltmag"]),{"type":"modify","abilities":["forkmage"],"addEffects":[st("swildfmg","target",when=selfhas("sfjupmag"))]}]),
             ("tbrokgmg","Broken Ground",[trig("cast",st("sbrkgdmg"),abilities=["quakemag"])]),
             ("tlongqmg","Rolling Shatter",[{"type":"modify","abilities":["quakemag"],"overrides":{"effects":[{"type":"status","affects":"enemies","around":"target","radius":15,"status":"squak2mg"}]}},mod(["quakemag"],"cooldown",add=P['lqcd'])])],
       "55":[("tstfrtmg","Stormfront",[trig("cast",dmg(P['fork']*P['sf'],when=selfhas("sstormmg")),abilities=["fireball"])]),
             ("tqsentmg","Quick Sentinel",[trig("crit",dmg(P["sent"]*P["qs"],when=has("ssentimg")),**({"cooldown":P["qscd"]} if P["qscd"] else {}))]),
             ("tssentmg","Storm Sentinel",[trig("cast",st("ssstrmmg"),abilities=["sentinmg"])])]}
    for t in T.values():
        for i,n,e in t: S.append({"id":i,"name":n,"kind":"hidden","effects":e})
    talents={k:[{"id":i,"name":n,"grants":[{"status":i}]} for i,n,e in t] for k,t in T.items()}
    for x in A+S: x.setdefault("icon","fire"); x.setdefault("description",x["name"])
    sp=[{"id":"elemental","name":"Elemental","role":"damage","status":"selemmag","abilities":ele},
        {"id":"blood","name":"Blood","role":"healer","status":"sbloodmg","abilities":[x["id"] for x in BL]}]
    return {"id":"mage","name":"Mage","description":"Draft.","colors":{"major":"#4060c0","minor":"#c0d0ff"},
      "primaryStats":["intellect"],"resources":[{"key":"mana","name":"Mana","kind":"mana","color":"#5a7fd8"}],
      "armor":[{"type":"cloth","level":1}],"weapons":["staff","dagger","wand"],"offhands":[],
      "levelCurve":P["curve"],"autoAttackCurve":[[l,P["auto"]/c] for l,c in P["curve"]],"startingGear":{"weapon":"staff"},
      "abilities":A,"statuses":S,"specializations":sp,"talents":talents,
      "passives":[{"status":"sfreecrt","level":22}] if P['freecrit'] else [],"mastery":{"name":"Arcana","status":"smastmag"}}
def u(a,c=None): return {"use":a,"if":c} if c else {"use":a}
def rots():
    cds=["btstormm","bmomentm","rstormmg","sentinmg"]
    draw=["drawinmg","mana.percent < %g" % P["drawat"]]
    R={"lean":["rstormmg","sentinmg","fjoltmag","fireball"],
       "trim":["rstormmg","sentinmg",draw,["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","fireball"]+(["ispearmg"] if P['isfill'] else []),
       "full":cds+[draw,"quakemag",["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","shjoltmg","fireball"]+(["ispearmg"] if P['isfill'] else []),
       "pack":P['packrot'] or cds+[draw,"quakemag",["ispearmg","has(sinstspm)"],["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","forkmage"],
       "solo":P['soloadd']+["quakemag",["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","fireball"]}
    if P['extra']: R.update(json.load(open(P['extra'])))
    for k in R:
        R[k]=[a for a in R[k] if (a[0] if isinstance(a,list) else a) not in P['drop']]
        if k!="lean":
            i=next(j for j,a in enumerate(R[k]) if isinstance(a,list) and a[0]=="ispearmg") if any(isinstance(a,list) and a[0]=="ispearmg" for a in R[k]) else None
            if i is not None and ["ispearmg",P["ssline"]] not in R[k]: R[k].insert(i,["ispearmg",P["ssline"]])
            if P['bfline'] and i is not None: R[k].insert(i,["ispearmg","has(sbficemg)"])
    out=[]
    for n,l in [("full",R.pop("full"))]+list(R.items()):
        out.append({"name":n,"spec":"elemental","for":"damage","lists":{"main":[u(*a) if isinstance(a,list) else u(a) for a in l]}})
    out.append({"name":"bsolo","spec":"blood","for":"damage","lists":{"main":[u("bsprymag"),u("bsnapmag"),u("bboltmag")]}})
    out.append({"name":"bbolt","spec":"blood","for":"damage","lists":{"main":[u("bsnapmag"),u("bboltmag")]}})
    return {"class":"stock-system:mage","rotations":out,"focuses":[{"name":"typical","weights":{"critRating":1,"hasteRating":1}}]}
for k in("main","low"):
    MD=os.environ.get("MAGDIR","mag"); d=f"{HERE}/{MD}/{k}/stock-system"; shutil.rmtree(f"{HERE}/{MD}/{k}",ignore_errors=True)
    shutil.copytree(f"{ROOT}/stock/stock-system",d)
    json.dump(build(),open(f"{d}/records/classes/mage.json","w"),indent=1)
    if os.environ.get("SHIP"):
        import subprocess; f=f"{d}/records/classes/mage.json"; subprocess.run(["python3",f"{HERE}/mag_record.py",f],check=True,env={**os.environ,"GEN":f},stdout=subprocess.DEVNULL)
    os.makedirs(f"{HERE}/{MD}/{k}/rot/rotations"); json.dump(rots(),open(f"{HERE}/{MD}/{k}/rot/rotations/mage.json","w"),indent=1)
