"""healmodel.py [PARAMS.json] [levels]: a small model of Life healing a group of four, to tune its three rotations.

The engine's bots heal by "first heal that's ready", so they can't play a rotation; this stands in. Units: health as
a share of the tank's most (the tank 1, the other three 0.9 each), mana as a share of the healer's bar, back at
1/50 a second in a fight as the engine has it. Sizes follow docs/balance.md: a main heal is 40% of the tank from
20 (30% before) for 17% of the bar. The tank takes the pace rule's two elites, uneven hits that come to 75% of
what main heals back to back heal; the others take light hits, and everyone an area hit every 20 s.
A rotation's share is full play's mana per minute over its own; "falls" counts anyone who would have died."""
import json,random,sys
USES={}
class Wipe(Exception): pass
WIPES=[]
FALLS=[]
P=dict(dm=.40,dm_lo=.30,dmc=.174,mend=.20,mendc=.109,mendcd=6,bark=.25,barkc=.09,barkcd=6,shieldx=1.2,
       gg=.30,ggd=12,ggc=.06,harv=1.0,harvc=.03,harvcd=10,quickcd=30,rain=.25,raind=10,rainc=.12,raincd=30,
       leaves=.20,leavesc=.20,oak=.5,oakd=8,oakcd=120,grow=.025,growd=15,growcd=120,growc=.10,
       ever=.40,everd=20,evercd=180,lw=.3,lwd=15,lwcd=180,lwdr=.10,
       pace=.75,party=.006,aoe=.10,aoeevery=20,secs=360,runs=30,fallcost=.45,dmat=.8,pull=0,crisis={},lwat=.4,oakat=.35,killevery=20,regen=.02,gcrit=0,ghaste=0,gvers=0,gmast=0,tal=(),steady=.3,steadymax=4,fbark=1.0,sap=.15,cleanc=.85,cleanref=.5,tithe=.03,titheat=.9,boltc=.02,well=.005,late=.06,latemax=1.0,seed=.5,wind=.8,windat=.5,trunkc=1.0,qseason=5,downpour=.10,rsc=.5,rsd=.5,mode='',delay=1.0,blanketat=2,blanketlow=.8,ggslow=1.0,ggfast=1.0,gglo=.5,ggstart=1.0,burst=0,burstevery=30,burstlen=4,leanlow=('bark','shieldx'),leanat=.8,leanbarkany=0,leanfrom=20,leanlowto=20,leanmend=.6,barkat=.95,leandm=.65,leangg=.75,ggtank=.9,ggparty=.8,harvat=.6,leandmat=1.0,quickx=1.0,quickat=.4,quickfree=0,mastk=0)
LEARN=dict(mend=1,dm=10,bark=10,gg=16,shieldx=18,harv=20,lw=20,quick=24,rain=26,leaves=30,oak=40,grow=50,ever=60)
LEAN={"mend","dm","gg"}
TRIM=LEAN|{"bark","shieldx","harv","leaves","rain","lw"}
ROT={"lean":LEAN,"trim":TRIM,"full":TRIM|{"quick","ever","oak","grow"}}
def fight(level,rot,seed,P=P):
    R=random.Random(seed); R2=random.Random(seed*7+3); TL=set(P['tal']); hs=1+P['ghaste']/100; G=1+(P['gvers']+(0 if P['mastk'] else P['gmast']))/100; MK=P['mastk']*P['gmast']/100; cc=(5+P['gcrit'])/100
    if 'sap' in TL and 'bark' in ROT[rot]|set(P['leanlow']): pass
    has=lambda k: (k in ROT[rot] or (rot=='lean' and k in P['leanlow'] and level<P['leanlowto'])) and level>=LEARN[k] and not (k=='bark' and 'sap' in TL) and not (k=='harv' and 'wind' in TL)
    if rot=='lean': P=dict(P,dmat=P['leandm'],ggtank=P['leangg'],ggparty=P['leangg'])
    H=[1.0,.9,.9,.9]; hp=H[:]; shield=[0.]*4; sapo=[False]*4; hots={}; rain={}; spent=0.; falls=0; over=0.; healed=0.
    hist=[]; gstart={}; steadyn=0; sapready=[False]; cd={}; gcd=0.; casting=None; quick=False; oak=grow=ever=lw=-1; lwon=False; crisis=False; t=0.; dt=.1; tick=1.
    dm=P['dm'] if level>=20 else P['dm_lo']; intake=P['pace']*dm/3/2
    nxt=[.5,1.5]+[R.uniform(0,3) for _ in range(3)]; aoe=P['aoeevery']
    qpend=[False]; qfree=[False]
    def heal(i,n,direct=False):
        nonlocal over,healed
        n*=G*(1+MK*((shield[i]>0)+(i in hots)))
        if direct and qpend[0]: n*=P['quickx']; qpend[0]=False
        if R2.random()<cc: n*=2
        if direct and has("shieldx") and shield[i]>0 and not sapo[i]: n*=P['shieldx']
        if direct and t<ever: shield[i]=max(shield[i],n*P['ever']); sapo[i]=False
        g=min(n,H[i]-hp[i]); over+=n-g; healed+=g; hp[i]+=g
        return n-g
    def harvest(i,mult=1.0):
        per,end=hots.pop(i); amt=per*(end-t)*P['harv']*mult/hs
        if P.get('harvfix'): amt=P['harvfix']*mult  # the shipped record's stand-in: a fixed heal
        if 'late' in TL: amt*=P['latefix'] if P.get('latefix') else 1+min(P['late']*(t-gstart.get(i,t)),P['latemax'])
        heal(i,amt,True)
        if 'seed' in TL:
            for j in [j for j in sorted(range(4),key=lambda j:hp[j]/H[j]) if j!=i][:2]: heal(j,P['seedfix'] if P.get('seedfix') else amt*P['seed'])
        if 'qseason' in TL: cd['quick']=cd.get('quick',0)-P['qseason']
    def hurt(i,n):
        nonlocal falls
        if i==0 and t<oak: n*=1-P['oak']
        if t<lw: n*=1-P['lwdr']
        a=min(shield[i],n); shield[i]-=a; hp[i]-=n-a
        if 'wind' in TL and i in hots and hp[i]>0 and hp[i]/H[i]<P['windat'] and level>=LEARN['harv'] and cd.get('harv',0)<=t: harvest(i,P['wind']); cd['harv']=t+P['harvcd']; USES['wind']=USES.get('wind',0)+1
        if hp[i]<=0 and P['pull'] and i==0: WIPES.append((round(t),round(1+P['regen']*t-spent,2))); raise Wipe()
        if hp[i]<=0: falls+=1; FALLS.append((i,round(t,1),round(n,2))); hp[i]=H[i]*.5
    def sapw(i):
        if 'sap' in TL and level>=LEARN['bark'] and shield[i]<P['sap']: shield[i]=P['sap']; sapo[i]=True
    def ready(k): return cd.get(k,0)<=t
    USES.clear()
    def press(k,cost,cdv=0,cast=0,on=0):
        nonlocal spent,gcd,casting,quick,steadyn
        if k=='mend' and 'rising' in TL and R2.random()<P['rsc']: sapready[0]=True
        if k=='dm':
            if 'clean' in TL: cost*=P['cleanc']
            if sapready[0]: cost*=1-P['rsd']; sapready[0]=False
            if 'steady' in TL: cast-=P['steady']*min(steadyn,P['steadymax']); steadyn+=1
        else: steadyn=0
        if k=='gg' and level>=LEARN['harv']: gstart[on]=t
        if k in ('mend','harv','dm','leaves') and qfree[0]: cost*=1-P['quickfree']; qfree[0]=False
        if k in ('mend','harv') and quick: quick=False
        cast/=hs; spent+=cost; gcd=t+1.5/hs; USES[k]=USES.get(k,0)+1
        if cdv: cd[k]=t+cdv
        if cast:
            if quick: quick=False; casting=(t,k,on,1.0)
            else: casting=(t+cast,k,on,1.0)
    while t<P['secs']:
        if P['pull']:
            alive=P['pull']-int(t//P['killevery'])
            if alive<=0: return (True,t,1+P['regen']*t-spent)
            if 1+P['regen']*t-spent<0 and not casting and t>=gcd: t+=dt; continue
        else: alive=2
        for e in (0,1):
            if t>=nxt[e]: hurt(0,intake*alive*R.uniform(.5,1.5)*(P['burst'] if P['burst'] and (t%P['burstevery'])>=P['burstevery']-P['burstlen'] else 1)); nxt[e]=t+2.
        hist.append([hp[j]/H[j] for j in range(4)])
        for i in (1,2,3):
            if t>=nxt[i+1]: hurt(i,P['party']*3*R.uniform(.5,1.5)); nxt[i+1]=t+3.
        if t>=aoe:
            for i in range(4): hurt(i,P['aoe']*R.uniform(.8,1.2))
            aoe=t+P['aoeevery']
        if lwon and t>=lw:
            lwon=False
            for i in range(4): H[i]/=1+P['lw']; hp[i]=min(hp[i],H[i])
        if t>=tick:
            tick+=1
            for i,(per,end) in list(hots.items()):
                k=P['ggslow']+(P['ggfast']-P['ggslow'])*min(1,max(0,(P['ggstart']-hp[i]/H[i])/(P['ggstart']-P['gglo'])))
                k=min(k,max(0.,end-t+1)); heal(i,per*hs*k); end-=k-1; hots[i]=(per,end)
                if t>=end: del hots[i]
            for i,(per,end) in list(rain.items()):
                if t<=end: heal(i,per*hs)
                if t>=end: del rain[i]
            if t<grow:
                for i in range(4): heal(i,P['grow']*hs)
        if 'well' in TL: spent-=P['well']*dt
        if casting and t>=casting[0]:
            _,k,i,qx=casting; casting=None
            if k=="dm":
                o=heal(i,dm*qx,True); sh=0
                if 'fbark' in TL and o>0: sh=min(o*P['fbark'],P['bark']); shield[i]=max(shield[i],sh); sapo[i]=False
                if 'clean' in TL and o>sh: spent-=P['cleanref']*P['dmc']*P['cleanc']*(o-sh)/(dm*G)
            if k=="bolt": spent-=P['tithe'] if 'tithe' in TL else 0
            if k=="leaves":
                for j in sorted(range(4),key=lambda j:hp[j]/H[j])[:3]: heal(j,P['leaves']*qx,True)
        if casting or t<gcd: t+=dt; continue
        r=[hp[j]/H[j] for j in range(4)]
        if P['mode']=='late': r=hist[max(0,len(hist)-1-int(P['delay']/dt))]
        low=sorted(range(4),key=lambda j:r[j])
        if rot!='lean' and alive>2 and not crisis:
            crisis=True; P=dict(P,**P['crisis'])
        n=lambda b: sum(1 for x in r if x<b)
        if rot=="lean" and level>=P['leanfrom']:
            i=low[0]
            if r[i]>=P['leanat']: pass
            elif has("bark") and (i==0 or P['leanbarkany']) and shield[i]<=0 and ready("bark"): shield[i]=P['bark']; sapo[i]=False; press("bark",P['barkc'],P['barkcd'])
            elif ready("mend") and r[i]<P['leanmend']: heal(i,P['mend'],True); sapw(i); press("mend",P['mendc'],P['mendcd'])
            elif has("gg") and i not in hots: hots[i]=(P['gg']/P['ggd'],t+P['ggd']); press("gg",P['ggc'],on=i)
            elif r[i]<P['leandmat']: press("dm",P['dmc'],cast=3,on=i)
        elif P['mode']=='blanket' and has("gg") and min(r)>=P['blanketlow'] and not (has("rain") and ready("rain") and n(.85)>=3) and any(i not in hots or hots[i][1]-t<P['blanketat'] for i in range(4)):
            i=next(i for i in low if i not in hots or hots[i][1]-t<P['blanketat']); hots[i]=(P['gg']/P['ggd'],t+P['ggd']); press("gg",P['ggc'],on=i)
        elif has("oak") and r[0]<P['oakat'] and ready("oak"): cd["oak"]=t+P['oakcd']; USES['oak']=USES.get('oak',0)+1; oak=t+P['oakd']
        elif has("lw") and (n(.6)>=3 or r[0]<P['lwat']) and ready("lw"):
            cd["lw"]=t+P['lwcd']; USES['lw']=USES.get('lw',0)+1; lw=t+P['lwd']; lwon=True; gcd=t+1.5
            for i in range(4): H[i]*=1+P['lw']; hp[i]*=1+P['lw']; hots[i]=(P['gg']/P['ggd'],t+P['ggd'])
        elif has("quick") and r[low[0]]<P['quickat'] and ready("quick") and not quick: cd["quick"]=t+P['quickcd']; USES['quick']=USES.get('quick',0)+1; quick=True; qpend[0]=P['quickx']!=1.0; qfree[0]=P['quickfree']>0
        elif has("ever") and r[0]<.75 and ready("ever"): cd["ever"]=t+P['evercd']; USES['ever']=USES.get('ever',0)+1; ever=t+P['everd']
        elif has("grow") and n(.85)>=3 and ready("grow"):
            if 'trunk' in TL: grow=t+P['growd']/2; press("grow",P['growc']*P['trunkc'],P['growcd']/2)
            else: grow=t+P['growd']; press("grow",P['growc'],P['growcd'])
        elif has("rain") and n(.85)>=3 and ready("rain"):
            dp=P['downpour'] if 'downpour' in TL else 0
            for i in range(4): rain[i]=((P['rain']-dp)/P['raind'],t+P['raind'])
            for i in range(4):
                if dp: heal(i,dp)
            press("rain",P['rainc'],P['raincd'])
        elif has("leaves") and n(.7)>=3: press("leaves",P['leavesc'],cast=2)
        elif has("bark") and shield[0]<=0 and ready("bark") and r[0]<P["barkat"]:
            shield[0]=P['bark']; sapo[0]=False; press("bark",P['barkc'],P['barkcd'])
        elif has("gg") and not (P['mode']=='blanket' and min(r)<P['blanketlow']) and any(i not in hots and r[i]<(P['ggtank'] if i==0 else P['ggparty']) for i in low):
            i=next(i for i in low if i not in hots and r[i]<(P['ggtank'] if i==0 else P['ggparty']))
            hots[i]=(P['gg']/P['ggd'],t+P['ggd']); press("gg",P['ggc'],on=i)
        elif has("harv") and ready("harv") and any(i in hots and r[i]<P['harvat'] for i in low):
            i=next(i for i in low if i in hots and r[i]<P['harvat']); harvest(i); press("harv",P['harvc'],P['harvcd'])
        elif has("mend") and ready("mend") and r[low[0]]<.7:
            heal(low[0],P['mend'],True); sapw(low[0]); press("mend",P['mendc'],P['mendcd'])
        elif has("dm") and (r[0]<P['dmat'] or r[low[0]]<.55):
            press("dm",P['dmc'],cast=3,on=0 if r[0]<P['dmat'] else low[0])
        elif rot=='full' and 'tithe' in TL and min(r)>=P['titheat']: press("bolt",P['boltc'],cast=1.5)
        t+=dt
    return (spent+falls*P['fallcost'])*60/P['secs'],falls,over/(over+healed+1e-9)
def measure(level,P=P):
    out={}
    for rot in ROT:
        s=[fight(level,rot,x,P) for x in range(P['runs'])]
        out[rot]=tuple(sum(v[k] for v in s)/len(s) for k in range(3))
    return out
if __name__=="__main__":
    if len(sys.argv)>1 and sys.argv[1].endswith('.json'): P.update(json.load(open(sys.argv[1])))
    lv=[int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]
    for l in lv:
        o=measure(l); f=o["full"][0]
        print(f"{l}: full {f:.2f} bars/min, falls {o['full'][1]:.2f}, overheal {o['full'][2]*100:.0f}% | "+" | ".join(f"{k} {f/o[k][0]*100:.0f}% falls {o[k][1]:.2f}" for k in ("lean","trim")))

def pull(level,rot,n,P=P,runs=100):
    """Wins of `runs` pulls of n elites, mana capped and a tank death a wipe."""
    P=dict(P,pull=n,secs=999); w=0
    for x in range(runs):
        try:
            if fight(level,rot,1000+x,P)[0]: w+=1
        except Wipe: pass
    return w/runs
