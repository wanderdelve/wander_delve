"""Writes a draft Warrior (Destroyer) and its rotations into two copies of stock-system:
'main' for a target above 20% health, 'low' where Finish works at any health."""
import json,shutil,os,sys
HERE=os.path.dirname(os.path.abspath(__file__)); ROOT=os.path.join(HERE,'..','..')
P=dict(slam=.22,jab=.07,wreck=.62,flank=.20,finish=.42,hay=.75,cleave=.16,whirl=.17,bleed=.03,
       swing=17,crit=5,jabr=8,charger=15,spree=1.2,outfl=5,haste=20,auto=1.0,curve=None,cslam=15,cwreck=15,cflank=10,chay=15,cfin=15,hayt=2,heavyc=30,heavy=2.2,quickk={},openw=1,restl=5,extra=None,chargw=5,curves={})
if len(sys.argv)>1: P.update(json.loads(sys.argv[1]))
def dmg(c,**k): return {"type":"damage","affects":"target","amount":{"attackPower":c},**k}
def rage(n): return {"type":"resource","affects":"self","resource":"rage","amount":n}
def st(s,to="self"): return {"type":"status","affects":to,"status":s}
def ab(id,name,level,eff,cost=0,cd=0,target="enemy",**k):
    a={"id":id,"name":name,"level":level,"target":target,"effects":eff,"tags":k.pop("tags",["strike"])}
    if target=="enemy": a.update(range="melee",school="physical")
    if cost: a["cost"]=[{"resource":"rage","amount":cost}]
    if cd: a["cooldown"]=cd
    a.update(k); return a
def build(low):
    A=[ab("slamxwar","Slam",1,[dmg(P['slam'])],P['cslam']),
       ab("jabxxwar","Jab",1,[dmg(P['jab']),rage(P['jabr'])],0,6),
       ab("chargwar","Charge",2,[{"type":"move","affects":"self","kind":"charge"},{**rage(P["charger"]),"when":[{"not":{"since":"attack","below":P["chargw"]}}]}],0,15,range=75,tags=["movement"]),
       ab("cleavwar","Cleaving Slash",4,[{"type":"damage","affects":"enemies","around":"target","radius":10,"max":3,"amount":{"attackPower":P['cleave']}},{"type":"status","affects":"self","status":"sfreesla","when":[{"status":"twidexxx","on":"self"},{"targetsHitAtLeast":2}]}],20),
       ab("wreckwar","Wreck",10,[dmg(P['wreck'])],P['cwreck'],8),
       ab("flankwar","Flanking Blow",10,[dmg(P['flank']),st("soutfwar","target")],P["cflank"],12),
       ab("finiswar","Finish",20,[dmg(P['finish'])],15,**({} if low else {"requires":[{"health":"target","below":20}]})),
       ab("wcryxwar","War Cry",20,[{"type":"status","affects":"allies","radius":90,"status":"swcryxwa"}],0,180,"self",gcd=0,tags=["cooldown"]),
       ab("spreewar","Wrecking Spree",24,[st("sspreewa")],0,120,"self",gcd=0,tags=["cooldown"]),
       ab("whirlwar","Whirling Slash",30,[{"type":"damage","affects":"enemies","radius":12,"amount":{"attackPower":P['whirl']}}],25,8),
       ab("haymawar","Haymaker",40,[dmg(P['hay'])],P['chay'],20,castTime=P['hayt']),
       ab("serrawar","Serrated Blades",50,[st("sserrawa")],0,120,"self",gcd=0,tags=["cooldown"]),
       ab("warpawar","Warpath",60,[{"type":"cooldown","affects":"self","reset":True,"abilities":["chargwar","wreckwar","whirlwar"]}],0,60,"self",gcd=0,tags=["cooldown"])]
    A.append(ab("swindwar","Second Wind",6,[st("ssecondw")],0,60,"self",tags=["heal"]))
    spec=["wreckwar","flankwar","finiswar","spreewar","whirlwar","haymawar","serrawar","warpawar"]
    for x in A:
        if x["id"] in P["curves"]: x["levelCurve"]=P["curves"][x["id"]]
    buff=lambda id,n,e,d,**k:{"id":id,"name":n,"kind":k.pop("kind","buff"),"effects":e,"duration":d,**k}
    S=[{"id":"sdestrwa","name":"Destroyer","kind":"hidden","effects":[{"type":"none"}]},
       {"id":"sragexwa","name":"Rage","kind":"hidden","effects":[
          {"type":"trigger","on":"dealDamage","hit":"auto","effect":rage(P['swing'])},
          {"type":"trigger","on":"takeDamage","hit":"direct","effect":rage(3)}]},
       {"id":"scritxwa","name":"Crit rage","kind":"hidden","effects":[{"type":"trigger","on":"crit","when":[{"status":"sdestrwa","on":"self"}],"effect":rage(P['crit'])}]},
       {"id":"smastxwa","name":"Might","kind":"hidden","effects":[{"type":"modify","tag":"strike","change":"damage","multiply":1,"mastery":1}]},
       buff("soutfwar","Outflanked",[{"type":"stat","stat":"critTaken","add":P['outfl']}],15,kind="debuff"),
       buff("swcryxwa","War Cry",[{"type":"stat","stat":"haste","add":P['haste']}],15),
       buff("sspreewa","Wrecking Spree",[{"type":"stat","stat":"damageDone","multiply":P['spree']}],15),
       buff("sserrawa","Serrated Blades",[{"type":"trigger","on":"dealDamage","hit":"direct","effect":st("sbleedwa","target")}],15),
       buff("sbleedwa","Serrated",[{"type":"periodic","every":2,"does":"damage","category":"bleed","school":"physical","amount":{"attackPower":P['bleed']}}],6,kind="debuff",stacking="stack",maxStacks=10)]
    mod=lambda ids,ch,**k:{"type":"modify","abilities":ids,"change":ch,**k}
    trig=lambda on,eff,**k:{"type":"trigger","on":on,"effect":eff,**k}
    cdr=lambda ids,**k:{"type":"cooldown","affects":"self","abilities":ids,**k}
    S.append(buff("ssecondw","Second Wind",[{"type":"periodic","every":1,"does":"heal","amount":{"maxHealth":.025}},
        {"type":"periodic","every":1,"does":"resource","resource":"rage","amount":3,"when":[{"status":"tangryxx","on":"self"}]}],10))
    S.append(buff("sfreesla","Free Slam",[mod(["slamxwar"],"cost",resource="rage",set=0)],10,consumedBy={"abilities":["slamxwar"]}))
    S.append(buff("sexposed","Exposed",[{"type":"modify","abilities":["finiswar"],"ignores":["requires"]}],15,consumedBy={"abilities":["finiswar"]}))
    T={"15":[("theavyxx","Heavy Slam",[mod(["slamxwar"],"cost",resource="rage",set=P['heavyc']),mod(["slamxwar"],"damage",multiply=P['heavy'])]),
             ("tquickxx","Quick Hands",[trig("crit",cdr(["jabxxwar"],reset=True),**P['quickk'])]),
             ("twidexxx","Wide Arc",[trig("dealDamage",st("sfreesla"),abilities=["cleavwar"],hit="others")])],
       "25":[("tangryxx","Angry Breath",[{"type":"none"}])],
       "45":[("texposed","Exposed",[trig("cast",st("sexposed"),abilities=["flankwar"])])],
       "55":[("topenwxx","Open Wounds",[{"type":"modify","abilities":["wreckwar"],"addEffects":[{"type":"consume","affects":"target","status":"sbleedwa","dealsLeft":P['openw'],"keeps":True,"when":[{"status":"sserrawa","on":"self"}]}]}]),
             ("trestlxx","Restless",[trig("cast",cdr(["spreewar"],by=P['restl']),abilities=["flankwar"])])]}
    for t in T.values():
        for i,n,e in t: S.append({"id":i,"name":n,"kind":"hidden","effects":e})
    talents={k:[{"id":i,"name":n,"grants":[{"status":i}]} for i,n,e in t] for k,t in T.items()}
    sp={"id":"destroyer","name":"Destroyer","role":"damage","status":"sdestrwa","abilities":spec}
    if P['curve']: sp["levelCurve"]=P['curve']
    for x in A+S: x.setdefault("icon","broadsword"); x.setdefault("description",x["name"])
    return {"id":"warrior","name":"Warrior","description":"Draft.","colors":{"major":"#a04030","minor":"#e0c070"},
      "primaryStats":["strength"],"resources":[{"key":"rage","name":"Rage","kind":"rage","color":"#d04040","max":100}],
      "armor":[{"type":"chain","level":1},{"type":"plate","level":40}],"weapons":["greatsword","greataxe","maul","polearm"],"offhands":[],
      "autoAttackCurve":[[l,P["auto"]/c] for l,c in (P["curve"] or [[1,1]])],"startingGear":{"weapon":"greatsword"},"abilities":A,"statuses":S,"specializations":[sp],"talents":talents,
      "passives":[{"status":"sragexwa","level":1},{"status":"scritxwa","level":18}],"mastery":{"name":"Might","status":"smastxwa"}}
def u(a,c=None): return {"use":a,"if":c} if c else {"use":a}
def rots(low):
    ex=[u("finiswar")] if low else []
    # What each rotation presses. A level that lacks an ability skips it.
    R={"lean":["spreewar","chargwar","wreckwar","*","slamxwar"],
     "trim":["serrawar","spreewar","chargwar","wreckwar","haymawar","*","jabxxwar","slamxwar"],
     "full":["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"],
     "solo":["angry","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]}
    if P['extra']: R.update(json.load(open(P['extra'])))
    out=[]
    for n,l in [("full",R.pop("full"))]+list(R.items()):
        L=[]
        for a in l:
            if isinstance(a,list): L.append(u(*a))
            elif a=="*": L+=ex+([] if low else [u("finiswar","has(sexposed)")])
            elif a=="angry": L.append(u("swindwar","has(tangryxx) && rage < 70"))
            elif a=="warp": L.append(u("warpawar","cooldown(wreckwar) > 4"))
            elif a=="chargwar": L.append(u(a,"time < 1"))
            else: L.append(u(a))
        out.append({"name":n,"spec":"destroyer","for":"damage","lists":{"main":L}})
    return {"class":"stock-system:warrior","rotations":out,"focuses":[{"name":"typical","weights":{"critRating":1,"hasteRating":1}}]}
for k in("main","low"):
    d=f"{HERE}/{k}/stock-system"; shutil.rmtree(f"{HERE}/{k}",ignore_errors=True)
    shutil.copytree(f"{ROOT}/stock/stock-system",d)
    json.dump(build(k=="low"),open(f"{d}/records/classes/warrior.json","w"),indent=1)
    os.makedirs(f"{HERE}/{k}/rot/rotations"); json.dump(rots(k=="low"),open(f"{HERE}/{k}/rot/rotations/warrior.json","w"),indent=1)
