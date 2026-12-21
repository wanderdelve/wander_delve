"""Writes a draft Warrior (Destroyer) and its rotations into two copies of stock-system:
'main' for a target above 20% health, 'low' where Finish works at any health."""
import json,shutil,os,sys
HERE=os.path.dirname(os.path.abspath(__file__)); ROOT=os.path.join(HERE,'..','..')
P=dict(slam=.22,jab=.07,wreck=.62,flank=.20,finish=.42,hay=.75,cleave=.16,whirl=.17,bleed=.03,
       swing=17,crit=5,jabr=8,charger=15,spree=1.2,outfl=5,haste=20,auto=1.0,curve=None,cslam=15,cwreck=15,cflank=10,chay=15,cfin=15,hayt=2,heavyc=30,heavy=2.2,quickk={},openw=1,restl=5,extra=None,chargw=5,curves={},sslam=.30,pjab=.15,gpound=.20,pswing=11,pdt=[[10,.8]],pmul=None,pthreat=[[10,1.2],[20,1.3],[40,1.4],[60,1.5]],blockc=100,pcleave=.16,hobble=.10,chob=5,hobcd=6,hitback=.10,gpslow=5,openx=3,pchargr=15,opens=5,blockr=6,costblock=10,pcurve=None,fightb=3,setupk=3,rollt=1.0,rolld=3,lowsw=1.0,afters=1.0,fuse=2,bounce=3,payback=.6,riposte=1,heavyp=2.8,disstand=0,disgcd0=0,cgp=20,spreest=0,warpr=0,serm=10,setupd=1,pool=0,spool=.3,pfrac=1/6,pdur=20,owx=.2,wreckr=0,sprd=15,chdmg=0,chstun=0.5,chmin=0,cmax=3,cbonus=0,wbonus=0,cwh=25,warc=0,ccl=20)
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
       ab("chargwar","Charge",2,[{"type":"move","affects":"self","kind":"charge"}]+([dmg(P["chdmg"]),st("schstnwa","target")] if P["chdmg"] else [])+[{**rage(P["charger"]),"when":[{"not":{"since":"attack","below":P["chargw"]}}]},{**rage(P["pchargr"]-P["charger"]),"when":[{"not":{"since":"attack","below":P["chargw"]}},{"status":"sprotewa","on":"self"}]},{"type":"status","affects":"self","status":"sopenwar","when":[{"status":"sprotewa","on":"self"}]}],0,15,range=75,minRange=P["chmin"],tags=["movement"]),
       ab("opnxwar","Charge opener",2,([dmg(P["chdmg"]),st("schstnwa","target")] if P["chdmg"] else [])+[{**rage(P["charger"]),"when":[{"not":{"since":"attack","below":P["chargw"]}}]},{**rage(P["pchargr"]-P["charger"]),"when":[{"not":{"since":"attack","below":P["chargw"]}},{"status":"sprotewa","on":"self"}]},{"type":"status","affects":"self","status":"sopenwar","when":[{"status":"sprotewa","on":"self"}]}],0,0,gcd=0),
       ab("cleavwar","Cleaving Slash",4,[{"type":"damage","affects":"enemies","around":"target","radius":10,"max":P['cmax'],"amount":{"attackPower":P['cleave']}}]+([{"type":"damage","affects":"enemies","around":"target","radius":10,"max":P['cmax'],"amount":{"attackPower":P['cleave']*P['cbonus']},"when":[{"targetsHitAtLeast":3}]}] if P['cbonus'] else [])+([] if P['warc'] else [{"type":"status","affects":"self","status":"sfreesla","when":[{"status":"twidexxx","on":"self"},{"targetsHitAtLeast":2}]}]),P['ccl']),
       ab("wreckwar","Wreck",10,[dmg(P["wreck"])]+([rage(P["wreckr"])] if P["wreckr"] else []),P['cwreck'],8),
       ab("flankwar","Flanking Blow",10,[dmg(P['flank']),st("soutfwar","target")],P["cflank"],12),
       ab("finiswar","Finish",20,[dmg(P['finish'])],15,**({} if low else {"requires":[{"health":"target","below":20}]})),
       ab("wcryxwar","War Cry",20,[{"type":"status","affects":"allies","radius":90,"status":"swcryxwa"}],0,180,"self",gcd=0,tags=["cooldown"]),
       ab("spreewar","Wrecking Spree",24,[st("sspreewa")],0,120,"self",gcd=0,tags=["cooldown"]),
       ab("whirlwar","Whirling Slash",30,[{"type":"damage","affects":"enemies","radius":12,"amount":{"attackPower":P['whirl']}}]+([{"type":"damage","affects":"enemies","radius":12,"amount":{"attackPower":P['wbonus']},"when":[{"targetsHitAtLeast":4}]}] if P['wbonus'] else []),P['cwh'],8),
       ab("haymawar","Haymaker",40,[dmg(P['hay'])],P['chay'],20,castTime=P['hayt']),
       ab("serrawar","Serrated Blades",50,[st("sserrawa")],0,120,"self",gcd=0,tags=["cooldown"]),
       ab("hitbkwar","Hit Back",46,[st("shitbkwa")],0,90,"self",gcd=0,tags=["cooldown"]),
       ab("warpawar","Warpath",60,[{"type":"cooldown","affects":"self","reset":True,"abilities":["chargwar","wreckwar","whirlwar"]}]+([rage(P['warpr'])] if P['warpr'] else []),0,60,"self",gcd=0,tags=["cooldown"])]
    sh=[{"wielding":"shield"}]
    A+=[ab("sslamwar","Shield Slam",10,[dmg(P['sslam'])],P['cslam'],0,replaces="slamxwar",requires=sh),
       ab("tauntwar","Taunt",10,[{"type":"taunt","affects":"target","duration":4}],0,8,range=75,gcd=0,tags=["taunt"]),
       ab("hobblwar","Hobble",10,[dmg(P['hobble']),st("shobblwa","target")],P['chob'],P['hobcd']),
       ab("blockwar","Block",20,[st("sblockwa")],P['costblock'],10,"self",gcd=0,requires=sh,tags=["defense"]),
       ab("diginwar","Dig In",24,[st("sdiginwa")],0,180,"self",gcd=0,tags=["defense"]),
       ab("disarwar","Disarm",26,[st("sdisarwa","target")]+([st("sdisstnd")] if P['disstand'] else []),0,45,tags=["defense"],**({"gcd":0} if P['disgcd0'] else {})),
       ab("gpounwar","Ground Pound",30,[{"type":"damage","affects":"enemies","radius":10,"amount":{"attackPower":P['gpound']}},{"type":"status","affects":"enemies","radius":10,"status":"sgpounwa"}],P['cgp'],10),
       ab("refuswar","Refuse to Fall",50,[st("srefuswa")],0,180,"self",gcd=0,tags=["defense"])]
    A.append(ab("swindwar","Second Wind",6,[st("ssecondw")],0,60,"self",tags=["heal"]))
    prot=["sslamwar","tauntwar","hobblwar","blockwar","diginwar","disarwar","gpounwar","refuswar"]
    spec=["wreckwar","flankwar","finiswar","spreewar","whirlwar","haymawar","serrawar","warpawar"]
    for x in A:
        if P['pmul'] and x["id"] in ("sslamwar","gpounwar","hobblwar"): x["levelCurve"]=P['pmul']
        if x["id"] in P["curves"]: x["levelCurve"]=P["curves"][x["id"]]
    buff=lambda id,n,e,d,**k:{"id":id,"name":n,"kind":k.pop("kind","buff"),"effects":e,**({"duration":d} if d is not None else {}),**k}
    S=[{"id":"sdestrwa","name":"Destroyer","kind":"hidden","effects":[{"type":"none"}]},
       {"id":"sragexwa","name":"Rage","kind":"hidden","effects":[
          {"type":"trigger","on":"dealDamage","hit":"auto","effect":rage(P['swing']),"when":[{"status":"sdestrwa","on":"self"}]},
          {"type":"trigger","on":"dealDamage","hit":"auto","effect":rage(P['pswing']),"when":[{"status":"sprotewa","on":"self"}]},
          {"type":"trigger","on":"takeDamage","hit":"direct","effect":rage(3)},
          {"type":"trigger","on":"block","effect":rage(P['blockr']),"when":[{"status":"sblockwa","on":"self"}],**({"cooldown":P["bcd"]} if P.get("bcd") else {})}]},
       {"id":"scritxwa","name":"Crit rage","kind":"hidden","effects":[{"type":"trigger","on":"crit","when":[{"status":"sdestrwa","on":"self"}],"effect":rage(P['crit'])}]},
       {"id":"smastxwa","name":"Might","kind":"hidden","effects":
         # Destroyer: Wreck, Finish and Haymaker refund rage, more with mastery
         [{"type":"trigger","on":"cast","abilities":["wreckwar","finiswar","haymawar"],"when":[{"status":"sdestrwa","on":"self"}],
           "effect":{"type":"resource","affects":"self","resource":"rage","amount":{"mastery":P.get("mref",0.4)}}},
          {"type":"trigger","on":"cast","abilities":["wreckwar","finiswar","haymawar"],"when":[{"status":"sdestrwa","on":"self"}],
           "effect":{"type":"status","affects":"self","status":"smslamwa"}},
         # Protector: a block heals back a mastery-grown share of the hit, standing in for stopping more of it, and gives a little rage
          {"type":"trigger","on":"block","when":[{"status":"sprotewa","on":"self"}],
           "effect":{"type":"heal","affects":"self","amount":{"shareOfTrigger":P.get("pblk",0.0214),"byMastery":100}}},
         ]+([{"type":"trigger","on":"block","when":[{"status":"sprotewa","on":"self"}],
           "effect":{"type":"resource","affects":"self","resource":"rage","amount":P.get("pblkr",2)},**({"cooldown":P["bcd"]} if P.get("bcd") else {})}] if P.get("pblkr",2) else [])+[
          {"type":"trigger","on":"block","when":[{"status":"sprotewa","on":"self"}],
           "effect":{"type":"resource","affects":"self","resource":"rage","amount":{"mastery":P.get("pblkm",0.3),**({"maximum":P["pblkmax"]} if P.get("pblkmax") else {})}},**({"cooldown":P["bcd"]} if P.get("bcd") else {})}]+([{"type":"stat","stat":"threat","multiply":1,"mastery":P["pthm"]}] if P.get("pthm") else [])},
       buff("smslamwa","Might",[{"type":"modify","abilities":["slamxwar"],"change":"damage","multiply":1,"mastery":P.get("mslam",3)}],10,consumedBy={"abilities":["slamxwar"]}),
       buff("schstnwa","Charge Stun",[{"type":"control","control":"stun"}],P["chstun"],kind="debuff"),
       buff("soutfwar","Outflanked",[{"type":"stat","stat":"critTaken","add":P['outfl']}],15,kind="debuff"),
       buff("swcryxwa","War Cry",[{"type":"stat","stat":"haste","add":P['haste']}],15),
       buff("sspreewa","Wrecking Spree",[{"type":"modify","abilities":["slamxwar","jabxxwar","wreckwar","flankwar","haymawar","finiswar"],"change":"damage","multiply":P['spree']}] if P['spreest'] else [{"type":"stat","stat":"damageDone","multiply":P['spree']}],P['sprd']),
       buff("sserrawa","Serrated Blades",[{"type":"trigger","on":"dealDamage","hit":"direct","effect":st("sbleedwa","target")}],15),
       buff("sbleedwa","Serrated",[{"type":"periodic","every":2,"does":"damage","category":"bleed","school":"physical","amount":{"attackPower":P['bleed']}}],6,kind="debuff",stacking="stack",maxStacks=P['serm'])]
    if P['pool']: S=S[:-2]+[
       buff("sserrawa","Serrated Blades",[{"type":"trigger","on":"dealDamage","hit":"direct","effect":{**st("sbleedwa","target"),"amount":{"shareOfTrigger":P['spool']}}},
                                          {"type":"trigger","on":"dealDamage","hit":"direct","when":[{"status":"topenwxx","on":"self"}],"effect":{**st("sbleedwa","target"),"amount":{"shareOfTrigger":P['spool']*P['owx']}}}],15),
       buff("sbleedwa","Serrated",[{"type":"periodic","every":1,"does":"damage","category":"bleed","school":"physical","amount":{"shareOfTrigger":P['pfrac']}}],P['pdur'],kind="debuff",stacking="pool",noCrit=True)]
    S+=[{"id":"sprotewa","name":"Protector","kind":"hidden","effects":[{"type":"stat","stat":"maxHealth","multiply":1.1}]},
       buff("sblockwa","Block",[{"type":"stat","stat":"block","add":P['blockc']}],6),
       buff("sdiginwa","Dig In",[{"type":"stat","stat":"damageTaken","multiply":.6}],10),
       buff("sdisstnd","Disarm stand-in",[{"type":"stat","stat":"damageTaken","multiply":.8}],6),
       buff("sdisarwa","Disarmed",[{"type":"stat","stat":"damageDone","multiply":.8}],6,kind="debuff"),
       buff("sparrywa","Parry",[{"type":"stat","stat":"parry","add":P.get("parry",5)}],None,kind="hidden"),
       buff("shobblwa","Hobbled",[{"type":"stat","stat":"movementSpeed","multiply":0.5}],10,kind="debuff"),
       buff("sgpounwa","Ground Pound",[{"type":"stat","stat":"attackSpeed","add":-P["gpslow"]}],12,kind="debuff"),
       buff("shitbkwa","Hit Back",[{"type":"trigger","on":"takeDamage","hit":"direct","cooldown":.5,"effect":dmg(P['hitback'])}],10),
       buff("sopenwar","Opening Charge",[{"type":"stat","stat":"threat","multiply":P['openx']}],P['opens']),
       buff("srefuswa","Refuse to Fall",[{"type":"stat","stat":"maxHealth","multiply":1.3}],12)]
    if P.get("blkmark"):  # tallies for the Block check: a short marker for each block, and each block made during Block
        S[[x["id"] for x in S].index("sragexwa")]["effects"]+=[
          {"type":"trigger","on":"block","effect":st("zbkallwa")},
          {"type":"trigger","on":"block","effect":st("zbkdurwa"),"when":[{"status":"sblockwa","on":"self"}]}]
        S+=[buff("zbkallwa","mark",[{"type":"none"}],0.2,kind="hidden"),buff("zbkdurwa","mark",[{"type":"none"}],0.2,kind="hidden")]
    prev=1
    for i,(l,m) in enumerate(P['pdt']):
        S.append({"id":f"sdtak{i}wa","name":"Protector toughness","kind":"hidden","effects":[{"type":"stat","stat":"damageTaken","multiply":m/prev,"when":[{"status":"sprotewa","on":"self"}]}]}); prev=m
    prev=1
    for i,(l,m) in enumerate(P['pthreat']):
        S.append({"id":f"sthre{i}wa","name":"Protector threat","kind":"hidden","effects":[{"type":"stat","stat":"threat","multiply":m/prev,"when":[{"status":"sprotewa","on":"self"}]}]}); prev=m
    mod=lambda ids,ch,**k:{"type":"modify","abilities":ids,"change":ch,**k}
    trig=lambda on,eff,**k:{"type":"trigger","on":on,"effect":eff,**k}
    cdr=lambda ids,**k:{"type":"cooldown","affects":"self","abilities":ids,**k}
    S.append(buff("ssecondw","Second Wind",[{"type":"periodic","every":1,"does":"heal","amount":{"maxHealth":.025}},
        {"type":"periodic","every":1,"does":"resource","resource":"rage","amount":P.get("angr",3),"when":[{"status":"tangryxx","on":"self"}]}],10))
    S.append(buff("sfreesla","Free Slam",[mod(["slamxwar","sslamwar"],"cost",resource="rage",set=0)],10,consumedBy={"abilities":["slamxwar","sslamwar"]}))
    S.append(buff("ssetupwa","Set-Up",[mod(["haymawar"],"castTime",add=-P['hayt']/P['setupk'])]+([mod(["haymawar"],"damage",multiply=P['setupd'])] if P['setupd']!=1 else []),30,stacking="stack",maxStacks=P['setupk'],consumedBy={"abilities":["haymawar"]}))
    S.append(buff("saftersh","Aftershock",[{"type":"periodic","every":3,"does":"damage","school":"physical","amount":{"attackPower":P['gpound']*P['afters']}}],3,kind="debuff"))
    S.append(buff("sexposed","Exposed",[{"type":"modify","abilities":["finiswar"],"ignores":["requires"]}],15,consumedBy={"abilities":["finiswar"]}))
    T={"15":[("theavyxx","Heavy Slam",[mod(["slamxwar","sslamwar"],"cost",resource="rage",set=P['heavyc']),mod(["slamxwar"],"damage",multiply=P['heavy']),mod(["sslamwar"],"damage",multiply=P['heavyp'])]),
             ("triposte","Riposte",[trig("parry",cdr(["jabxxwar"],reset=True))]),
             ("tquickxx","Quick Hands",[trig("crit",cdr(["jabxxwar"],reset=True),**P['quickk'])]),
             ("twidexxx","Wide Arc",[trig("dealDamage",rage(P['warc']),abilities=["cleavwar"],atTargets=3,cooldown=1)] if P['warc'] else [trig("dealDamage",st("sfreesla"),abilities=["cleavwar"],hit="others")])],
       "25":[("tangryxx","Angry Breath",[{"type":"none"}]),
             ("tfightxx","Fighting Breath",[trig("cast",{"type":"extend","affects":"self","status":"ssecondw","seconds":P['fightb']},abilities=["wreckwar"])]),
             ("tfreshxx","Fresh Breath",[{"type":"none"}]),
             ("tlowswee","Low Sweep",[mod(["hobblwar"],"",overrides={"effects":[dmg(P['hobble']),{"type":"status","affects":"enemies","radius":15,"cone":120,"status":"shobblwa"}]})]),
             ("tcalledx","Called Out",[trig("cast",st("sfreesla"),abilities=["tauntwar"])]),
             ("ttwobird","Two Birds",[{"type":"none"}])],
       "45":[("texposed","Exposed",[trig("cast",st("sexposed"),abilities=["flankwar"])]),
             ("tsetupxx","Set-Up",[trig("cast",st("ssetupwa"),abilities=["wreckwar"])]),
             ("trollxxx","Rolling Slash",[mod(["whirlwar"],"",overrides={"channel":{"duration":P['rolld'],"ticks":P['rolld']},"castWhileMoving":True}),mod(["whirlwar"],"damage",multiply=P['rollt'])]),
             ("tbounceb","Bounce Back",[trig("block",cdr(["disarwar"],by=P['bounce']))]),
             ("talwaysr","Always Ready",[{"type":"none"}]),
             ("taftersx","Aftershock",[trig("cast",{"type":"status","affects":"enemies","radius":10,"status":"saftersh"},abilities=["gpounwar"])])],
       "55":[("topenwxx","Open Wounds",[{"type":"none"}] if P['pool'] else [{"type":"modify","abilities":["wreckwar"],"addEffects":[{"type":"consume","affects":"target","status":"sbleedwa","dealsLeft":P['openw'],"keeps":True,"when":[{"status":"sserrawa","on":"self"}]}]}]),
             ("trestlxx","Restless",[trig("cast",cdr(["spreewar"],by=P['restl']),abilities=["flankwar"])]),
             ("tendless","Endless Spree",[{"type":"none"}]),
             ("tshortfu","Short Fuse",[trig("cast",cdr(["diginwar"],by=P['fuse']),abilities=["sslamwar"])]),
             ("treflexx","Reflex",[{"type":"none"}]),
             ("tpayback","Payback",[{"type":"trigger","on":"statusEnds","statuses":["srefuswa"],"effect":{"type":"damage","affects":"enemies","radius":10,"amount":{"attackPower":P['payback']}}}])]}
    for t in T.values():
        for i,n,e in t: S.append({"id":i,"name":n,"kind":"hidden","effects":e})
    talents={k:[{"id":i,"name":n,"grants":[{"status":i}]} for i,n,e in t] for k,t in T.items()}
    sp={"id":"destroyer","name":"Destroyer","role":"damage","status":"sdestrwa","abilities":spec}
    pp={"id":"protector","name":"Protector","role":"tank","status":"sprotewa","abilities":prot,"offhands":["shield"]}
    if P['pcurve']: pp["levelCurve"]=P['pcurve']
    for x in A+S: x.setdefault("icon","broadsword"); x.setdefault("description",x["name"])
    return {"id":"warrior","name":"Warrior","description":"Draft.","colors":{"major":"#a04030","minor":"#e0c070"},
      "primaryStats":["strength"],"resources":[{"key":"rage","name":"Rage","kind":"rage","color":"#d04040","max":100}],
      "armor":[{"type":"chain","level":1},{"type":"plate","level":40}],"weapons":["greatsword","greataxe","maul","polearm","sword","axe","mace"],"offhands":[],**({"levelCurve":P["curve"]} if P["curve"] else {}),
      "autoAttackCurve":[[l,P["auto"]/c] for l,c in (P["curve"] or [[1,1]])],"startingGear":{"weapon":"greatsword"},"abilities":A,"statuses":S,"specializations":[sp,pp],"talents":talents,
      "passives":[{"status":"sragexwa","level":1},{"status":"sparrywa","level":8},{"status":"scritxwa","level":18}]+[{"status":f"sthre{i}wa","level":l} for i,(l,m) in enumerate(P['pthreat'])]+[{"status":f"sdtak{i}wa","level":l} for i,(l,m) in enumerate(P['pdt'])],"mastery":{"name":"Might","status":"smastxwa"}}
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
            elif a=="angry": L.append(u("swindwar","has(tangryxx) && rage < 30"))
            elif a=="jabp": L.append(u("jabxxwar","rage < 8"))
            elif a=="warp": L.append(u("warpawar","cooldown(wreckwar) > 4"))
            elif a=="chargwar": L.append(u(a,"time < 1"))
            else: L.append(u(a))
        out.append({"name":n,"spec":"destroyer","for":"damage","lists":{"main":L}})
    PR={"lean":["wcryxwar","gpounwar","diginwar","sslamwar","jabxxwar"],
     "trim":["wcryxwar","chargwar","gpounwar","diginwar","blockwar","sslamwar","jabxxwar"],
     "full":["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"],
     "solo":["chargwar","gpounwar","blockwar","disarwar","hobblwar","jabxxwar","sslamwar"]}
    if P.get('pextra'): PR.update(json.load(open(P['pextra'])))
    for n,l in [("full",PR.pop("full"))]+list(PR.items()):
        L=[]
        for a in l:
            if isinstance(a,list): L.append(u(*a))
            elif a=="chargwar": L.append(u(a,"time < 1"))
            elif a=="sslamwar": L+= [u("cleavwar","enemies(10) >= 2")]+[u(a)]
            else: L.append(u(a))
        out.append({"name":n,"spec":"protector","for":"tanking","lists":{"main":L}})
    return {"class":"stock-system:warrior","rotations":out,"focuses":[{"name":"typical","weights":{"critRating":1,"hasteRating":1}}]}
for k in("main","low"):
    d=f"{HERE}/{k}/stock-system"; shutil.rmtree(f"{HERE}/{k}",ignore_errors=True)
    shutil.copytree(f"{ROOT}/stock/stock-system",d)
    json.dump(build(k=="low"),open(f"{d}/records/classes/warrior.json","w"),indent=1)
    os.makedirs(f"{HERE}/{k}/rot/rotations"); json.dump(rots(k=="low"),open(f"{HERE}/{k}/rot/rotations/warrior.json","w"),indent=1)
