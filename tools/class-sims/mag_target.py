"""mag_target.py: the target curve (share of full play by abilities in) at a level, plus an offset for packs."""
import sys
def lerp(x,pts):
    for (x0,y0),(x1,y1) in zip(pts,pts[1:]):
        if x0<=x<=x1: return y0+(y1-y0)*(x-x0)/(x1-x0)
    return pts[-1][1] if x>pts[-1][0] else pts[0][1]
def target(level,n,k,off=0):
    n23=lerp(level,[(10,2),(20,3),(40,4),(60,5)]); n90=lerp(level,[(10,4),(60,8)])
    pts=[(1,40),(n23,66.7),(max(n90,n23+.5),90),(max(n,n90+.5),100)]
    return min(100,lerp(k,pts)+off)
if __name__=="__main__":
    import re
    off=float(sys.argv[2]) if len(sys.argv)>2 else 0
    for line in open(sys.argv[1]):
        l,rest=line.split(":",1); l=int(l); v=[int(x) for x in re.findall(r" (\d+)",rest)]
        t=[round(target(l,len(v),k+1,off)) for k in range(len(v))]
        print(l," ".join(f"{a}/{b}({a-b:+d})" for a,b in zip(v,t)))
