"""mag_hsize.py PARAMS [levels]: on the shipped Mage record, what Transfusion and Red Rain heal per cast as a share of a
same-level tank's health (1.1 times the mage's own in typical gear, as dru_hsize.py takes it), against the heal model."""
import json,subprocess,os,sys
p=json.load(open(sys.argv[1])); D="md_hs"
R={"tr":["trnsfmag"],"rr":["redrnmag"]}
json.dump(R,open(D+"_x.json","w"))
subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":D+"_x.json"})],check=True,env={**os.environ,"MAGDIR":D,"SHIP":"1"},stdout=subprocess.DEVNULL)
for k in ("main","low"):
    f=f"{D}/{k}/rot/rotations/mage.json"; d=json.load(open(f))
    for r in d["rotations"]:
        if r["name"] in R: r["spec"]="blood"; r["for"]="healing"
    json.dump(d,open(f,"w"),indent=1)
WANT={"trnsfmag":lambda L:.40 if L>=20 else .30,"redrnmag":lambda L:.21}
for L in (sys.argv[2] if len(sys.argv)>2 else "10 20 30 40 50 60").split():
    o=subprocess.run(["./dru_hpr",D,L,"1","90","4","uncommon","5","1","brief","tr,rr"],capture_output=True,text=True,env={**os.environ,"SPEC":"blood","CLASS":"mage","FOCUS":"","BEFORE":"","TALENTS":"{}"})
    if o.returncode: print(o.stderr[-800:]); sys.exit(1)
    for x in o.stdout.splitlines():
        if x.startswith("heal "):
            q=x.split(); a=q[1]; v=float(q[2]); mh=float(q[-1]); share=v/(1.1*mh); w=WANT[a](int(L))
            print(L,a,f"{share*100:.1f}% of a tank (model {w*100:.0f}%) factor {w/share:.3f}",flush=True)
