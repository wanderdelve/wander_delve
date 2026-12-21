"""war_reshift.py FILE: greedy output re-read with auto-attack as the curve's first ability (n = buttons + 1)."""
import re,sys,os
OFF=float(os.environ.get('WAROFF','0'))
def interp(pts,x):
    for (x0,y0),(x1,y1) in zip(pts,pts[1:]):
        if x<=x1: return y0+(y1-y0)*(x-x0)/(x1-x0) if x1>x0 else y1
    return pts[-1][1]
blocks=re.split(r"== \w+ (\d+)\n",open(sys.argv[1]).read())[1:]
for lv,body in zip(blocks[::2],blocks[1::2]):
    L=int(lv); rows=re.findall(r"\+(\w+)\s+cx\s+\d+\s+(?:threat\s+)?([\d.]+)%(?:\s+taken score\s+([\d.]+)%)?",body)
    N=len(rows)+1; ln=interp([(10,2),(20,3),(40,4),(60,5)],L); rn=4+(L-10)*.08
    tgt=lambda n: min(100,interp([(1,40),(ln,66.7),(rn,90),(N,100)],n)+OFF) if n<N else 100
    pts=[(i+2,a,float(v),t) for i,(a,v,t) in enumerate(rows)]
    worst=max(abs(v-tgt(n)) for n,a,v,t in pts)
    lean=next((n for n,a,v,t in pts if v>=66.7*0.95),None); red=next((n for n,a,v,t in pts if v>=90*0.97),None)
    print(f"{L}: "+", ".join(f"{n}:{v:.0f}({v-tgt(n):+.0f})"+(f"/t{float(t):.0f}" if t else "") for n,a,v,t in pts)+f" | worst {worst:.0f}")
