"""war_scale.py PARAMS SPEC: rescales the spec's level curve so full play meets its target at each level (twice), writing PARAMS back."""
import json,subprocess,sys,os,re
P,spec=sys.argv[1],sys.argv[2]
T={"destroyer":{10:1.1,20:1.2,30:1.25,40:1.3,50:1.35,60:1.4},"protector":{10:1,15:1,20:1,30:1,40:1,50:1,60:1}}[spec]
key="curve" if spec=="destroyer" else "pmul"
for it in range(2):
    d=json.load(open(P)); pts=dict((l,m) for l,m in d[key])
    for l in T:
        if l not in pts or ("WSL" in os.environ and str(l) not in os.environ["WSL"].split(",")): continue
        out=subprocess.run(["python3","war_prefix.py",spec,str(l),"slamxwar" if spec=="destroyer" else "sslamwar","8"],env=dict(os.environ,WARP=P),capture_output=True,text=True).stdout
        m=re.search(r"full [\d.]+ = ([\d.]+) of base; swings alone (\d+)%",out); f,sw=float(m.group(1)),int(m.group(2))/100
        k=(T[l]-sw*f)/(f-sw*f); pts[l]=round(pts[l]*k,4); print(it,l,f,round(k,3),flush=True)
    d[key]=[[l,pts[l]] for l in sorted(pts)]; json.dump(d,open(P,'w'))
