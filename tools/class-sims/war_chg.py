"""war_chg.py ROTFILE: solo botsim fights at 10, 30 and 60 for both specs, starting 20 ft and 40 ft away, to see whether Charge stalls."""
import json,subprocess,sys,os,statistics as st
here=os.getcwd(); rot=sys.argv[1]
TAL={"destroyer":{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"},"protector":{"15":"theavyxx","45":"taftersx"}}
for spec,rname in (("destroyer","solo"),("protector","solo")):
    for lv in (10,30,60):
        row=[]
        for dist in (20,40):
            cfg={"world":"pk/fixture-world","class":"stock-system:warrior","level":lv,"specialization":spec,
                 "talents":{k:v for k,v in TAL[spec].items() if int(k)<=lv},
                 "typical":{"quality":"uncommon"},"creature":"gobl0001","creatureLevel":lv,"distance":dist,"arena":200,
                 "limit":120,"sloppiness":"perfect","bot":{"rotation":rname,"rotations":rot}}
            json.dump(cfg,open("war_chgcfg.json","w"))
            out=subprocess.run(["war_target/release/wanderdelve-botsim","--runs","10","--json","war_chgcfg.json"],env=dict(os.environ,DELVE_PACKAGES=f"{here}/pk"),capture_output=True,text=True)
            if out.returncode: print(out.stderr[-1500:]); sys.exit(1)
            R=json.loads(out.stdout[out.stdout.index('{'):])["runs"]
            uses=st.mean(r["byAbility"].get("chargwar",0)>0 or 0 for r in R)
            row.append(f"{dist}ft: kill {st.mean(r['timeToKill'] for r in R):5.1f}s walk {st.mean(r['walking'] for r in R):4.1f}s won {sum(r['won'] for r in R)}/10 timeout {sum(r['timedOut'] for r in R)}")
        print(f"{spec:9s} {lv}: "+"  |  ".join(row),flush=True)
