"""healmodel.py [PARAMS.json] [levels]: a small model of Life healing a group, to tune its three rotations.

Units: health as a share of the tank's most (the tank has 1, each of three others 0.9), mana as a share of the
healer's full bar (back at 1/50 a second, as the engine has it). The tank takes the healer-pace rule's two
same-level elites, about 10% of its health a second in uneven hits; the others take light hits and an area hit
every 20 s. The healer plays a priority list, and the model reports, for each rotation, the mana it spent to keep
everyone up over a fight, and anyone who fell. A rotation's share is full play's mana over its own."""
import json,random,sys
P=dict(dm=.40,dm_lo=.30,dmc=.17,mend=.20,mendc=.106,mendcd=6,bark=.25,barkc=.09,barkcd=6,shieldx=1.25,
       gg=.36,ggd=12,ggc=.06,harv=1.0,harvc=.02,harvcd=10,quick=30,rain=.30,raind=10,rainc=.16,raincd=30,
       leaves=.22,leavesc=.15,oak=.5,oakcd=120,grow=.02,growd=15,growcd=120,growc=.10,ever=.30,everd=20,evercd=180,
       intake=.10,party=.012,aoe=.15,secs=180,runs=40)
if len(sys.argv)>1 and sys.argv[1].endswith('.json'): P.update(json.load(open(sys.argv[1])))
LEARN=dict(mend=1,dm=10,bark=10,gg=16,shieldx=18,harv=20,quick=24,rain=26,leaves=30,oak=40,grow=50,ever=60)
ROT={"lean":{"mend","dm","bark","gg","leaves","oak","grow","shieldx"},
     "trim":{"mend","dm","bark","gg","leaves","oak","grow","shieldx","harv","quick","rain","ever"},
     "full":{"mend","dm","bark","gg","leaves","oak","grow","shieldx","harv","quick","rain","ever"}}
# Lean at 20 has Green Growth in place of Harvest (Harvest needs it); reduced adds Harvest, Quicken, Spring Rain
# and Evergreen. Full play's extra buttons are utility the model doesn't value, so full and reduced differ only in
# how well they're played: reduced doesn't time Harvest or save Quicken.
def fight(level,rot,seed):
    R=random.Random(seed); has=lambda k: k in ROT[rot] and level>=LEARN[k]
    H=[1.0,.9,.9,.9]; hp=H[:]; shield=[0]*4; hots={}; rain={}; spent=0; falls=0; over=0; healed=0
    cd={}; busy=0; gcd=0; casting=None; quick=False; oak=0; grow=0; ever=0; t=0.0; dt=.1
    nxt=[0.5,1.0,R.uniform(0,3),R.uniform(0,3),R.uniform(0,3)]; aoe=20
    dmmain=P['dm'] if level>=20 else P['dm_lo']
    def heal(i,n):
        nonlocal over,healed
        if has("shieldx") and shield[i]>0: n*=P['shieldx']
        g=min(n,H[i]-hp[i]); over+=n-g; healed+=g; hp[i]+=g
        if t<ever and n>0: shield[i]=max(shield[i],n*P['ever'])
    def hurt(i,n):
        nonlocal falls
        if i==0 and t<oak: n*=1-P['oak']
        a=min(shield[i],n); shield[i]-=a; n-=a; hp[i]-=n
        if hp[i]<=0: falls+=1; hp[i]=H[i]*.5
    def ready(k): return cd.get(k,0)<=t
    while t<P['secs']:
        # damage
        for e in (0,1):
            if t>=nxt[e]: hurt(0,P['intake']*R.uniform(.6,1.4)); nxt[e]=t+2.0
        for i in (1,2,3):
            if t>=nxt[i+1]: hurt(i,P['party']*3*R.uniform(.5,1.5)); nxt[i+1]=t+3.0
        if t>=aoe:
            for i in range(4): hurt(i,P['aoe']*R.uniform(.8,1.2))
            aoe=t+20
        # heals over time, each second
        if abs(t-round(t))<dt/2:
            for i,(per,end) in list(hots.items()):
                if t<end: heal(i,per)
                else: del hots[i]
            for i,(per,end) in list(rain.items()):
                if t<end: heal(i,per)
                else: del rain[i]
            if t<grow:
                for i in range(4): heal(i,P['grow'])
        # finishing a cast
        if casting and t>=casting[0]:
            _,k,i=casting; casting=None
            if k=="dm": heal(i,dmmain)
            if k=="leaves":
                for j in sorted(range(4),key=lambda j:hp[j]/H[j])[:3]: heal(j,P['leaves'])
        if casting or t<gcd: t+=dt; continue
        low=sorted(range(4),key=lambda j:hp[j]/H[j]); r=[hp[j]/H[j] for j in range(4)]
        def press(k,i=0,cost=0,cast=0,cdk=None,cdv=0):
            nonlocal spent,gcd,casting,quick
            spent+=cost; gcd=t+1.5
            if cdk: cd[cdk]=t+cdv
            if cast>0 and not quick: casting=(t+cast,k,i)
            elif cast>0: quick=False; casting=(t,k,i)
            return True
        hurt_n=sum(1 for x in r if x<.75)
        did=False
        if has("oak") and r[0]<.35 and ready("oak"): cd["oak"]=t+P['oakcd']; oak=t+8; did=True
        if not did and has("quick") and r[0]<.40 and ready("quick") and rot=="full": cd["quick"]=t+P['quick']; quick=True; did=True
        if not did and has("ever") and r[0]<.7 and ready("ever"): cd["ever"]=t+P['evercd']; ever=t+P['everd']; did=True
        if not did and has("grow") and sum(1 for x in r if x<.6)>=3 and ready("grow"): spent+=P['growc']; cd["grow"]=t+P['growcd']; grow=t+P['growd']; gcd=t+1.5; did=True
        if not did and has("rain") and hurt_n>=3 and ready("rain"):
            for i in range(4): rain[i]=(P['rain']/P['raind'],t+P['raind'])
            press("rain",cost=P['rainc'],cdk="rain",cdv=P['raincd']); did=True
        if not did and has("leaves") and hurt_n>=3: press("leaves",cost=P['leavesc'],cast=2); did=True
        if not did and has("bark") and shield[0]<=0 and ready("bark") and r[0]<.95:
            shield[0]=P['bark']; press("bark",cost=P['barkc'],cdk="bark",cdv=P['barkcd']); did=True
        if not did and has("gg"):
            for i in low:
                if i not in hots and r[i]<(.9 if i==0 else .8):
                    hots[i]=(P['gg']/P['ggd'],t+P['ggd']); press("gg",i,P['ggc']); did=True; break
        if not did and has("harv") and ready("harv"):
            for i in low:
                if i in hots and r[i]<(.6 if rot=="full" else .8):
                    per,end=hots.pop(i); heal(i,per*max(0,end-t)*P['harv']); press("harv",i,P['harvc'],cdk="harv",cdv=P['harvcd']); did=True; break
        if not did and has("mend") and ready("mend") and r[low[0]]<.7:
            heal(low[0],P['mend']); press("mend",low[0],P['mendc'],cdk="mend",cdv=P['mendcd']); did=True
        if not did and has("dm") and (r[0]<.6 or r[low[0]]<.5):
            i=0 if r[0]<.6 else low[0]; press("dm",i,P['dmc'],cast=3); did=True
        t+=dt
    return spent,falls,over/(over+healed+1e-9)
def share(level):
    out={}
    for rot in ROT:
        s=[fight(level,rot,x) for x in range(P['runs'])]
        out[rot]=(sum(a for a,_,_ in s)/len(s),sum(b for _,b,_ in s)/len(s),sum(c for _,_,c in s)/len(s))
    return out
if __name__=="__main__":
    lv=[int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]
    for l in lv:
        o=share(l); f=o["full"][0]
        print(f"{l}: full {f:.2f} bars, falls {o['full'][1]:.1f}, overheal {o['full'][2]*100:.0f}% | "+" | ".join(f"{k} {f/o[k][0]*100:.0f}% falls {o[k][1]:.1f}" for k in ("lean","trim")))
