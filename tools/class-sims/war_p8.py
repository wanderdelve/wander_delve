"""war_p8.py PARAMS: Destroyer on 5 and 8 targets. Area hits past 5 are scaled by sqrt(5/n) by hand (the engine has no such rule yet):
Whirling Slash's coefficient (and so Rolling Slash's ticks) is scaled for the 8-target run. Shares are of the Slam build on the same pack."""
import json,subprocess,sys,os,math
P=sys.argv[1]; level="60"; runs="6"
B=["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar"]
W=B[:6]+["whirlwar"]+B[6:]
rots={"st":B+["slamxwar"],"cl":B+["cleavwar"],"whcl":W+[["slamxwar","has(sfreesla)"],"cleavwar"]}
json.dump(rots,open("war_p8_rot.json","w"))
for pk,tal in (("5","best"),("8","best"),("5","pack"),("8","pack")):
    p=json.load(open(P)); p['extra']="war_p8_rot.json"
    k=math.sqrt(5/int(pk)) if int(pk)>5 else 1
    p['whirl']=p['whirl']*k; p['wbonus']=p.get('wbonus',0)*k
    subprocess.run(["python3","gen.py",json.dumps(p)],check=True)
    T={"best":{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"},"pack":{"15":"twidexxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}}[tal]
    out=subprocess.run(["./war_pr",".",level,pk,"360",runs,"uncommon","5","0","brief",",".join(rots)],env=dict(os.environ,TALENTS=json.dumps(T),FOCUS="crit"),capture_output=True,text=True,check=True).stdout
    v={l.split()[0]:float(l.split()[1]) for l in out.splitlines() if "%" in l}
    print(f"60 pack {pk} {tal:4s} talents (whirl x{k:.2f}): "+"  ".join(f"{n} {v[n]/v['st']:.2f}" for n in rots)+f"  (st {v['st']:.0f})",flush=True)
