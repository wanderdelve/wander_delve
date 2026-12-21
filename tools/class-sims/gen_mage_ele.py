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
  btsjolt=.34,btsd=20,btscd=180,
  freecrit=1,freeon=['ispearmg'],draw=20,drawat=15,drawd=6,drawcd=120,extra=None)
if len(sys.argv)>1: P.update(json.loads(sys.argv[1]))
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
def build():
    A=[ab("fireball","Fireball",10,[dmg(P['fb'],when=hasnt("sburnmag")),dmg(P['fb']*P['fbburn'],when=has("sburnmag"))],M(P['cfb']),castTime=P['fbcast']),
       ab("fjoltmag","Flame Jolt",10,[dmg(P['fj']),st("sburnmag","target")],M(P['cfj']),P['joltcd'],cooldownGroup="jolt"),
       ab("ispearmg","Ice Spear",10,[dmg(P['isp'])],M(P['cisp']),castTime=P['ispcast'],school="frost"),
       ab("forkmage","Forked Bolt",12,[dmg(P['fork'])],M(P['cfork']),castTime=P['forkcast'],school="nature",extraTargets={"max":P['forkn'],"radius":30,"share":P['forkshare']}),
       ab("frjoltmg","Frost Jolt",16,[dmg(P['frj']),st("schilmag","target"),st("sicermag")],M(P['cfrj']),P['joltcd'],school="frost",cooldownGroup="jolt"),
       ab("shjoltmg","Shocking Jolt",20,[dmg(P['shj']),{"type":"interrupt","affects":"target"}],M(P['cshj']),P['joltcd'],school="nature",cooldownGroup="jolt"),
       ab("bmomentm","Bright Moment",20,[st("sbrightm")],None,P['brightcd'],"self",gcd=0,tags=["cooldown"]),
       ab("rstormmg","Rising Storm",24,[st("sstormmg")],None,P['stormcd'],"self",gcd=0,tags=["cooldown"]),
       ab("quakemag","Quake",30,[st("squakemg","target")],M(P['cquake']),P['quakecd'],school="nature"),
       ab("sentinmg","Fire Sentinel",36,[st("ssentimg","target")],M(P['csent']),P['sentcd']),
       ab("drawinmg","Draw In",46,[{"type":"resource","affects":"self","resource":"mana","amount":{"maxResource":P['draw']/100,"resource":"mana"}}],None,P['drawcd'],"self",school="arcane",tags=["utility"],channel={"duration":P['drawd'],"ticks":3},
          castWhileMoving=False),
       ab("btstormm","Become the Storm",60,[st("sbtsmag")],None,P['btscd'],"self",gcd=0,tags=["cooldown"])]
    for x in A:
        if P['emul'] and x["id"] in CORE+("quakemag","sentinmg"): x["levelCurve"]=P['emul']
    ele=[x["id"] for x in A]
    buff=lambda id,n,e,d,**k:{"id":id,"name":n,"kind":k.pop("kind","buff"),"effects":e,"duration":d,**k}
    tick=lambda c,every=1,school="fire":{"type":"periodic","every":every,"does":"damage","school":school,"amount":{"spellPower":c}}
    S=[{"id":"selemmag","name":"Elemental","kind":"hidden","effects":[{"type":"none"}]},
       {"id":"smastmag","name":"Attunement","kind":"hidden","effects":[{"type":"modify","tag":"spell","change":"damage","multiply":1,"mastery":1}]},
       {"id":"sfreecrt","name":"Crits make the next spell free","kind":"hidden","effects":[{"type":"trigger","on":"crit","abilities":P['freeon'],"effect":st("sfreemag")}]},
       buff("sfreemag","Free spell",[{"type":"modify","tag":"spell","change":"cost","multiply":0}],10,consumedBy={"tag":"spell","uses":1}),
       buff("sburnmag","Burning",[tick(P['burn'],2)],P['burnd'],kind="debuff"),
       buff("sicermag","Ice Ready",[{"type":"modify","abilities":["ispearmg"],"change":"critChance","add":P['ispcrit']}],10,consumedBy={"abilities":["ispearmg"],"uses":P['icen']}),
       buff("schilmag","Chilled",[{"type":"stat","stat":"moveSpeed","multiply":.5}],P['chilld'],kind="debuff"),
       buff("squakemg","Quake",[tick(P['quake'],1,"nature"),{"type":"stat","stat":"moveSpeed","multiply":.7}],P['quaked'],kind="debuff"),
       buff("ssentimg","Fire Sentinel",[tick(P['sent'],1.5)],P['sentd'],kind="debuff"),
       buff("sstormmg","Rising Storm",[{"type":"stat","stat":"haste","add":P['storm']}],P['stormd']),
       buff("sbrightm","Bright Moment",[{"type":"stat","stat":"critChance","add":P['bright']}]+([{"type":"stat","stat":"critDamage","add":P['brightdmg']}] if P['brightdmg'] else []),P['brightd']),
       buff("sbtsmag","Become the Storm",[{"type":"modify","abilities":["fjoltmag","frjoltmg","shjoltmg"],"change":"cooldown","multiply":P['btsjolt']}],P['btsd'])]
    for x in A+S: x.setdefault("icon","fire"); x.setdefault("description",x["name"])
    sp=[{"id":"elemental","name":"Elemental","role":"damage","status":"selemmag","abilities":ele}]
    return {"id":"mage","name":"Mage","description":"Draft.","colors":{"major":"#4060c0","minor":"#c0d0ff"},
      "primaryStats":["intellect"],"resources":[{"key":"mana","name":"Mana","kind":"mana","color":"#5a7fd8"}],
      "armor":[{"type":"cloth","level":1}],"weapons":["staff","dagger","wand"],"offhands":[],
      "levelCurve":P["curve"],"autoAttackCurve":[[l,P["auto"]/c] for l,c in P["curve"]],"startingGear":{"weapon":"staff"},
      "abilities":A,"statuses":S,"specializations":sp,"talents":{},
      "passives":[{"status":"sfreecrt","level":22}] if P['freecrit'] else [],"mastery":{"name":"Attunement","status":"smastmag"}}
def u(a,c=None): return {"use":a,"if":c} if c else {"use":a}
def rots():
    cds=["btstormm","bmomentm","rstormmg","sentinmg"]
    draw=["drawinmg","mana.percent < %g" % P["drawat"]]
    R={"lean":["rstormmg","sentinmg","fjoltmag","fireball"],
       "trim":["rstormmg","sentinmg",draw,["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","fireball"],
       "full":cds+[draw,"quakemag",["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","shjoltmg","fireball"],
       "solo":["quakemag",["ispearmg","has(sicermag)"],["fjoltmag","target.refreshable(sburnmag)"],"frjoltmg","fireball"]}
    if P['extra']: R.update(json.load(open(P['extra'])))
    out=[]
    for n,l in [("full",R.pop("full"))]+list(R.items()):
        out.append({"name":n,"spec":"elemental","for":"damage","lists":{"main":[u(*a) if isinstance(a,list) else u(a) for a in l]}})
    return {"class":"stock-system:mage","rotations":out,"focuses":[{"name":"typical","weights":{"critRating":1,"hasteRating":1}}]}
for k in("main","low"):
    d=f"{HERE}/mag/{k}/stock-system"; shutil.rmtree(f"{HERE}/mag/{k}",ignore_errors=True)
    shutil.copytree(f"{ROOT}/stock/stock-system",d)
    json.dump(build(),open(f"{d}/records/classes/mage.json","w"),indent=1)
    os.makedirs(f"{HERE}/mag/{k}/rot/rotations"); json.dump(rots(),open(f"{HERE}/mag/{k}/rot/rotations/mage.json","w"),indent=1)
