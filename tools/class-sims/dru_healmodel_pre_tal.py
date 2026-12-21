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
       pace=.75,party=.006,aoe=.10,aoeevery=20,secs=360,runs=30,fallcost=.45,dmat=.8,pull=0,crisis={},lwat=.4,oakat=.35,killevery=20,regen=.02,leanlow=('bark','shieldx'),leanat=.8,leanbarkany=0,leanfrom=20,leanlowto=20,leanmend=.6,leandm=.65,leangg=.75,ggtank=.9,ggparty=.8,harvat=.6)
LEARN=dict(mend=1,dm=10,bark=10,gg=16,shieldx=18,harv=20,lw=20,quick=24,rain=26,leaves=30,oak=40,grow=50,ever=60)
LEAN={"mend","dm","gg"}
TRIM=LEAN|{"bark","shieldx","harv","leaves","rain","lw"}
ROT={"lean":LEAN,"trim":TRIM,"full":TRIM|{"quick","ever","oak","grow"}}
def fight(level,rot,seed,P=P):
    R=random.Random(seed); has=lambda k: (k in ROT[rot] or (rot=='lean' and k in P['leanlow'] and level<P['leanlowto'])) and level>=LEARN[k]
    if rot=='lean': P=dict(P,dmat=P['leandm'],ggtank=P['leangg'],ggparty=P['leangg'])
    H=[1.0,.9,.9,.9]; hp=H[:]; shield=[0.]*4; hots={}; rain={}; spent=0.; falls=0; over=0.; healed=0.
    cd={}; gcd=0.; casting=None; quick=False; oak=grow=ever=lw=-1; lwon=False; crisis=False; t=0.; dt=.1; tick=1.
    dm=P['dm'] if level>=20 else P['dm_lo']; intake=P['pace']*dm/3/2
    nxt=[.5,1.5]+[R.uniform(0,3) for _ in range(3)]; aoe=P['aoeevery']
    def heal(i,n,direct=False):
        nonlocal over,healed
        if direct and has("shieldx") and shield[i]>0: n*=P['shieldx']
        if direct and t<ever: shield[i]=max(shield[i],n*P['ever'])
        g=min(n,H[i]-hp[i]); over+=n-g; healed+=g; hp[i]+=g
    def hurt(i,n):
        nonlocal falls
        if i==0 and t<oak: n*=1-P['oak']
        if t<lw: n*=1-P['lwdr']
        a=min(shield[i],n); shield[i]-=a; hp[i]-=n-a
        if hp[i]<=0 and P['pull'] and i==0: WIPES.append((round(t),round(1+P['regen']*t-spent,2))); raise Wipe()
        if hp[i]<=0: falls+=1; FALLS.append((i,round(t,1),round(n,2))); hp[i]=H[i]*.5
    def ready(k): return cd.get(k,0)<=t
    USES.clear()
    def press(k,cost,cdv=0,cast=0,on=0):
        nonlocal spent,gcd,casting,quick
        spent+=cost; gcd=t+1.5; USES[k]=USES.get(k,0)+1
        if cdv: cd[k]=t+cdv
        if cast:
            if quick: quick=False; casting=(t,k,on)
            else: casting=(t+cast,k,on)
    while t<P['secs']:
        if P['pull']:
            alive=P['pull']-int(t//P['killevery'])
            if alive<=0: return (True,t,1+P['regen']*t-spent)
            if 1+P['regen']*t-spent<0 and not casting and t>=gcd: t+=dt; continue
        else: alive=2
        for e in (0,1):
            if t>=nxt[e]: hurt(0,intake*alive*R.uniform(.5,1.5)); nxt[e]=t+2.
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
            for d in (hots,rain):
                for i,(per,end) in list(d.items()):
                    if t<=end: heal(i,per)
                    if t>=end: del d[i]
            if t<grow:
                for i in range(4): heal(i,P['grow'])
        if casting and t>=casting[0]:
            _,k,i=casting; casting=None
            if k=="dm": heal(i,dm,True)
            if k=="leaves":
                for j in sorted(range(4),key=lambda j:hp[j]/H[j])[:3]: heal(j,P['leaves'],True)
        if casting or t<gcd: t+=dt; continue
        r=[hp[j]/H[j] for j in range(4)]; low=sorted(range(4),key=lambda j:r[j])
        if rot!='lean' and alive>2 and not crisis:
            crisis=True; P=dict(P,**P['crisis'])
        n=lambda b: sum(1 for x in r if x<b)
        if rot=="lean" and level>=P['leanfrom']:
            i=low[0]
            if r[i]>=P['leanat']: pass
            elif has("bark") and (i==0 or P['leanbarkany']) and shield[i]<=0 and ready("bark"): shield[i]=P['bark']; press("bark",P['barkc'],P['barkcd'])
            elif ready("mend") and r[i]<P['leanmend']: heal(i,P['mend'],True); press("mend",P['mendc'],P['mendcd'])
            elif has("gg") and i not in hots: hots[i]=(P['gg']/P['ggd'],t+P['ggd']); press("gg",P['ggc'])
            else: press("dm",P['dmc'],cast=3,on=i)
        elif has("oak") and r[0]<P['oakat'] and ready("oak"): cd["oak"]=t+P['oakcd']; USES['oak']=USES.get('oak',0)+1; oak=t+P['oakd']
        elif has("lw") and (n(.6)>=3 or r[0]<P['lwat']) and ready("lw"):
            cd["lw"]=t+P['lwcd']; USES['lw']=USES.get('lw',0)+1; lw=t+P['lwd']; lwon=True; gcd=t+1.5
            for i in range(4): H[i]*=1+P['lw']; hp[i]*=1+P['lw']; hots[i]=(P['gg']/P['ggd'],t+P['ggd'])
        elif has("quick") and r[0]<.4 and ready("quick") and not quick: cd["quick"]=t+P['quickcd']; USES['quick']=USES.get('quick',0)+1; quick=True
        elif has("ever") and r[0]<.75 and ready("ever"): cd["ever"]=t+P['evercd']; USES['ever']=USES.get('ever',0)+1; ever=t+P['everd']
        elif has("grow") and n(.85)>=3 and ready("grow"): grow=t+P['growd']; press("grow",P['growc'],P['growcd'])
        elif has("rain") and n(.85)>=3 and ready("rain"):
            for i in range(4): rain[i]=(P['rain']/P['raind'],t+P['raind'])
            press("rain",P['rainc'],P['raincd'])
        elif has("leaves") and n(.7)>=3: press("leaves",P['leavesc'],cast=2)
        elif has("bark") and shield[0]<=0 and ready("bark") and r[0]<.95:
            shield[0]=P['bark']; press("bark",P['barkc'],P['barkcd'])
        elif has("gg") and any(i not in hots and r[i]<(P['ggtank'] if i==0 else P['ggparty']) for i in low):
            i=next(i for i in low if i not in hots and r[i]<(P['ggtank'] if i==0 else P['ggparty']))
            hots[i]=(P['gg']/P['ggd'],t+P['ggd']); press("gg",P['ggc'])
        elif has("harv") and ready("harv") and any(i in hots and r[i]<P['harvat'] for i in low):
            i=next(i for i in low if i in hots and r[i]<P['harvat']); per,end=hots.pop(i)
            heal(i,per*(end-t)*P['harv'],True); press("harv",P['harvc'],P['harvcd'])
        elif has("mend") and ready("mend") and r[low[0]]<.7:
            heal(low[0],P['mend'],True); press("mend",P['mendc'],P['mendcd'])
        elif has("dm") and (r[0]<P['dmat'] or r[low[0]]<.55):
            press("dm",P['dmc'],cast=3,on=0 if r[0]<P['dmat'] else low[0])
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
