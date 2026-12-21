"""bloodmodel.py (sizes are for typical gear: 10 crit and 10 haste from ratings, which gnc and gnh take back out) [PARAMS.json] [levels]: Blood healing a group of four, the same model as healmodel.py with Blood's kit.
Units: health as a share of the tank's (tank 1, others .9); mana as a share of the bar, back at .02 a second.
Index 3 is the healer, whose own health pays for Sacrifice. Channels cost their mana up front and tick each second.
A rotation's share is full play's mana per minute over its own; a fall costs fallcost bars."""
import json,random,sys
USES={}; FALLS=[]; WIPES=[]; TRACE=None
class Wipe(Exception): pass
P=dict(tr=.40,tr_lo=.30,trc=.174,trd=3,
  pulse=.30,pulsed=12,pulsec=.07,
  deep=.60,deepd=18,deepc=.10,
  sac=.30,saccost=.40,saccd=20,
  rain=.07,raind=3,rainc=.18,
  rhd=6,rhcd=90,shd=10,shcd=300,ext=1.0,
  pace=.75,party=.006,aoe=.10,aoeevery=20,secs=360,runs=30,fallcost=.45,regen=.02,killevery=20,pull=0,
  tat=.75,lowat=.55,pt=.9,pp=.8,deepat=1.01,rainat=.8,rainn=3,rhat=.5,rhn=3,rhb=.8,rhh=3,sacat=.3,sacself=.6,shat=.25,
  crisis={},leanat=.85,tal={},gnc=1.1,gnh=1.1,crit=0,haste=0,vers=0,mast=0,mastk=1.0,bbm=.5,ovm=.5,ovh=.04,fcr=.5,spd=2,spm=1.25,rfx=.1,rfn=5,sfx=.15,stat=.5,lpm=1.0,soext=.5,mode='',blref=3,blspike=.6,late=1.0,latept=.8,latedeep=.8,burst=None,nowipe=0,rhm=2,cwm=1.0,bpm=1.0,leanself=0,leansac=1.0,leanpanic=0,leandeep=0,leanrh=0,tank1st=0,pback=0,sacfull=0,sacfree=.7,xsacfull=0,xsacfree=.7,mastlow=0)
LEARN=dict(pulse=10,tr=10,sac=12,ext=22,deep=24,rain=30,rh=50,sh=60)
LEAN={"pulse","tr","sac"}
TRIM=LEAN|{"ext","deep","rain"}
ROT={"lean":LEAN,"trim":TRIM,"full":TRIM|{"rh","sh"}}
def fight(level,rot,seed,P=P):
    R=random.Random(seed); C=random.Random(seed+7919); has=lambda k: k in ROT[rot] and level>=LEARN[k]
    T=lambda tier,name: level>=int(tier) and P['tal'].get(tier)==name
    hs=1+P['haste']/100; cc=(5+P['crit'])/100; hm=1+P['vers']/100
    pd=P['pulsed']*(P['spd'] if T('25','sp') else 1); pper=P['pulse']*(P['spm'] if T('25','sp') else 1)/pd
    trc=P['trc']; sacc=P['saccost']*(P['bbm'] if T('15','bb') else 1)
    flow=[None,0]; freetr=[False]
    H=[1.0,.9,.9,.9]; hp=H[:]; pulse={}; deep=None
    spent=0.; falls=0; over=0.; healed=0.
    cd={}; gcd=0.; chan=None; rh=sh=-1; crisis=False; t=0.; dt=.1; tick=1.
    tr=P['tr'] if level>=20 else P['tr_lo']; intake=P['pace']*tr/3/2
    nxt=[.5,1.5]+[R.uniform(0,3) for _ in range(3)]; aoe=P['aoeevery']; hist=[]; bnext=P['burst'][0] if P['burst'] else 1e9
    USES.clear()
    def heal(i,n,hot=False):
        nonlocal over,healed
        # Mastery: heals over time heal more. With mastlow (the 2026-12-20 design) only on an ally under that share of health.
        boost=hot and (not P['mastlow'] or hp[i]/H[i]<P['mastlow'])
        n*=hm*((1+P['mast']/100*P['mastk']) if boost else 1)/P['gnc']
        if C.random()<cc: n*=2
        g=min(n,H[i]-hp[i]); over+=n-g; healed+=g; hp[i]+=g; return n-g
    def hurt(i,n):
        nonlocal falls
        hp[i]-=n
        if hp[i]<=0 and t<sh: hp[i]=H[i]*.5; USES['saved']=USES.get('saved',0)+1; return
        if hp[i]<=0 and P['pull'] and not P['nowipe'] and i in (0,3): WIPES.append((round(t),i)); raise Wipe()
        if hp[i]<=0: falls+=1; FALLS.append((i,round(t,1))); hp[i]=H[i]*.5
    def ready(k): return cd.get(k,0)<=t
    def press(k,cost,cdv=0):
        nonlocal spent,gcd
        spent+=cost; gcd=t+1.5/hs; USES[k]=USES.get(k,0)+1
        if TRACE is not None: TRACE.append((round(t,1),k,[round(x,2) for x in hp]))
        if cdv: cd[k]=t+cdv
    def channel(k,on,d,cost):
        nonlocal chan
        if k=="tr" and freetr[0]: cost*=1-freetr[0]; freetr[0]=False
        if k=="tr" and T('45','lp') and on not in pulse: pulse[on]=[pper*P['lpm'],t+pd]
        if k=="tr" and T('25','ov') and cost:
            paid=max(0,min(P['ovh']*H[3],hp[3]-.2*H[3])); hp[3]-=paid; cost=P['trc']*(1-(1-P['ovm'])*paid/(P['ovh']*H[3]))
        press(k,cost); chan=[k,on,t+(d+1e-6)/hs,t+1/hs]
    def dopulse(i): pulse[i]=[pper,t+pd]; press("pulse",P['pulsec'])
    def sac(i):
        take=max(0,min(sacc*H[3],hp[3]-.2*H[3])); hp[3]-=take; heal(i,P['sac']*take/(sacc*H[3])); press("sac",0,0 if (T('55','fe') and t<rh) else P['saccd'])
        share=take/(sacc*H[3])
        if T('15','cw'): pulse[3]=[pper*P['cwm']*share,t+pd]
        if T('15','bp'): freetr[0]=P['bpm']*share
    while t<P['secs']:
        if P['pull']:
            alive=P['pull']-int(t//P['killevery'])
            if alive<=0: return (True,t,1+P['regen']*t-spent)
            if 1+P['regen']*t-spent<0 and not chan and t>=gcd: t+=dt; continue
        else: alive=2
        for e in (0,1):
            if t>=nxt[e]: hurt(0,intake*alive*R.uniform(.5,1.5)); nxt[e]=t+2.
        for i in (1,2,3):
            if t>=nxt[i+1]: hurt(i,P['party']*3*R.uniform(.5,1.5)); nxt[i+1]=t+3.
        if t>=bnext:
            hurt(0,P['burst'][1]*R.uniform(.9,1.1))
            for i in range(4): hurt(i,P['burst'][2]*R.uniform(.8,1.2))
            bnext=t+P['burst'][0]
        hist.append((t,[hp[j]/H[j] for j in range(4)]))
        if t>=aoe:
            for i in range(4): hurt(i,P['aoe']*R.uniform(.8,1.2))
            aoe=t+P['aoeevery']
        if t>=tick:
            tick+=1; m=(P['rhm'] if t<rh else 1)*hs/P['gnh']
            for i,(per,end) in list(pulse.items()):
                if t<=end:
                    spare=heal(i,per*m,True)
                    if P['pback'] and spare>0: back=min(P['pback']*spare,H[3]-hp[3]); hp[3]+=back; USES['back']=USES.get('back',0)+back
                if t>=end:
                    del pulse[i]
                    if T('25','fc'): spent-=P['fcr']*P['pulsec']
            if deep:
                if t<=deep[2]: heal(deep[0],deep[1]*m,True)
                if t>=deep[2]: deep=None
        if chan and t>=chan[3]:
            k,on=chan[0],chan[1]
            if k=="tr":
                if flow[0]!=on: flow[0]=on; flow[1]=0
                heal(on,tr/P['trd']*((1+P['rfx']*min(flow[1],P['rfn'])) if T('45','rf') else 1)); flow[1]+=1
                if T('45','sf'):
                    for j in list(pulse):
                        if j!=on: heal(j,tr/P['trd']*P['sfx'])
                if has("ext"):
                    if on in pulse: pulse[on][1]=min(pulse[on][1]+P['ext'],t+P['pulsed'])
                    if deep and deep[0]==on: deep[2]=min(deep[2]+P['ext'],t+P['deepd'])
            if k=="rain":
                for i in range(4):
                    heal(i,P['rain'])
                    if T('55','so'):
                        if i in pulse: pulse[i][1]=min(pulse[i][1]+P['soext'],t+pd)
                        if deep and deep[0]==i: deep[2]=min(deep[2]+P['soext'],t+P['deepd'])
            chan[3]+=1/hs
            if chan[3]>chan[2]: chan=None
        if T('55','st') and has("rh") and ready("rh") and any(hp[j]/H[j]<P['stat'] for j in pulse):
            cd["rh"]=t+P['rhcd']; rh=t+P['rhd']; USES['rh']=USES.get('rh',0)+1
        if chan or t<gcd: t+=dt; continue
        r=[hp[j]/H[j] for j in range(4)]
        if P['mode']=='late':
            while len(hist)>1 and hist[1][0]<=t-P['late']: hist.pop(0)
            r=hist[0][1] if hist[0][0]<=t-P['late'] else [1.0]*4
        low=sorted(range(4),key=lambda j:r[j])
        if rot!='lean' and alive>2 and not crisis: crisis=True; P=dict(P,**P['crisis'])
        if P['mode']=='late' and not crisis: P=dict(P,pt=min(P['pt'],P['latept']),deepat=min(P['deepat'],P['latedeep']),crisis={})
        n=lambda b: sum(1 for x in r if x<b)
        canSac=lambda i: has("sac") and (ready("sac") or (T('55','fe') and t<rh)) and i!=3 and hp[3]>.2*H[3]
        if rot=="lean":
            i=low[0] if (low[0]!=3 or r[3]<P['leanself']) else low[1]
            if r[i]>=P['leanat']: pass
            elif P['leanrh'] and level>=LEARN['rh'] and not T('55','st') and ready("rh") and (pulse or deep): cd["rh"]=t+P['rhcd']; rh=t+P['rhd']; USES['rh']=USES.get('rh',0)+1
            elif canSac(i) and r[3]>P['sacself'] and r[i]<P['leansac']: sac(i)
            elif P['leandeep'] and level>=LEARN['deep'] and not deep and i==0 and r[0]>=P['leanpanic']: deep=[0,P['deep']/P['deepd'],t+P['deepd']]; press("deep",P['deepc'])
            elif i not in pulse and r[i]>=P['leanpanic']: dopulse(i)
            else: channel("tr",i,P['trd'],trc)
        elif has("sh") and ready("sh") and r[0]<P['shat']: cd["sh"]=t+P['shcd']; sh=t+P['shd']; USES['sh']=USES.get('sh',0)+1
        elif canSac(low[0]) and r[low[0]]<P['sacat'] and r[3]>P['sacself']: sac(low[0])
        elif P['sacfull'] and canSac(low[0]) and r[3]>=(P['xsacfull'] if P['mode']=='' and P['xsacfull'] else P['sacfull']) and r[low[0]]<(P['xsacfree'] if P['mode']=='' and P['xsacfull'] else P['sacfree']): sac(low[0])
        elif has("rh") and not T('55','st') and ready("rh") and (n(P['rhb'])>=P['rhn'] or r[0]<P['rhat']) and len(pulse)+(deep is not None)>=P['rhh']:
            cd["rh"]=t+P['rhcd']; rh=t+P['rhd']; USES['rh']=USES.get('rh',0)+1
        elif has("rain") and n(P['rainat'])>=P['rainn']: channel("rain",None,P['raind'],P['rainc'])
        elif has("deep") and not deep and r[0]<P['deepat']: deep=[0,P['deep']/P['deepd'],t+P['deepd']]; press("deep",P['deepc'])
        elif has("tr") and r[0]<P['tank1st']: channel("tr",0,P['trd'],trc)
        elif has("pulse") and 0 not in pulse and r[0]<P['pt'] and not T('45','lp'): dopulse(0)
        elif has("pulse") and any(i not in pulse and r[i]<P['pp'] for i in (1,2,3)): dopulse(next(i for i in low if i and i not in pulse and r[i]<P['pp']))
        elif has("tr") and r[0]<P['tat']: channel("tr",0,P['trd'],trc)
        elif has("tr") and r[low[0]]<P['lowat']: channel("tr",low[0],P['trd'],trc)
        elif P['mode']=='blanket' and has("pulse") and any(i not in pulse or pulse[i][1]-t<P['blref'] for i in range(4)):
            dopulse(next(i for i in low if i not in pulse or pulse[i][1]-t<P['blref']))
        t+=dt
    return (spent+falls*P['fallcost'])*60/P['secs'],falls,over/(over+healed+1e-9)
def measure(level,P=P):
    out={}
    for rot in ROT:
        s=[fight(level,rot,x,P) for x in range(P['runs'])]
        out[rot]=tuple(sum(v[k] for v in s)/len(s) for k in range(3))
    return out
def pull(level,rot,n,P=P,runs=100):
    P=dict(P,pull=n,secs=999); w=0
    for x in range(runs):
        try:
            if fight(level,rot,1000+x,P)[0]: w+=1
        except Wipe: pass
    return w/runs
if __name__=="__main__":
    if len(sys.argv)>1 and sys.argv[1].endswith('.json'): P.update(json.load(open(sys.argv[1])))
    lv=[int(x) for x in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split()]
    for l in lv:
        o=measure(l); f=o["full"][0]
        print(f"{l}: full {f:.2f} bars/min, falls {o['full'][1]:.2f}, overheal {o['full'][2]*100:.0f}% | "+" | ".join(f"{k} {f/o[k][0]*100:.0f}% falls {o[k][1]:.2f}" for k in ("lean","trim")))
