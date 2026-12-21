"""mag_packlean.py PARAMS GSOLO_OUT: lean play (the single-target curve's 2/3 point) on a pack of four, as a share of full
pack play, with and without the basic area ability (Forked Bolt) added to lean's buttons."""
import json,subprocess,os,sys,re
p=json.load(open(sys.argv[1])); D=os.environ.get("MAGDIR","md_pl")
lean={}
for line in open(sys.argv[2]):
    l,rest=line.split(":",1); S=[]
    for a,v in re.findall(r"(\w+) (\d+)",rest):
        S.append(a)
        if int(v)>=67: break
    lean[int(l)]=S
ab=lambda a:a[0] if isinstance(a,list) else a
pk=p["packrot"]; ex={}
for l,S in lean.items():
    ex[f"l{l}"]=[a for a in pk if ab(a) in S] or ["ispearmg"]
    ex[f"f{l}"]=[a for a in pk if ab(a) in S+["forkmage"]]
ex["full"]=pk
json.dump(ex,open(D+"_lx.json","w"))
subprocess.run(["python3","gen_mage.py",json.dumps({**p,"extra":D+"_lx.json"})],check=True,env={**os.environ,"MAGDIR":D})
TAL={"15":"tbackfmg","45":"twildfmg","55":"tstfrtmg"}
for l,S in lean.items():
    o=subprocess.run(["./pr2",D,str(l),"4","60","10","uncommon","30","0","brief",f"full,l{l},f{l}"],capture_output=True,text=True,env={**os.environ,"FOCUS":"versatility","SPEC":"elemental","CLASS":"mage","TALENTS":json.dumps({k:v for k,v in TAL.items() if int(k)<=l})})
    d={x.split()[0]:float(x.split()[1]) for x in o.stdout.splitlines() if "%" in x}
    print(l,"lean",",".join(S),f"pack {d[f'l{l}']/d['full']*100:.0f}%, with Forked Bolt {d[f'f{l}']/d['full']*100:.0f}%",flush=True)
