"""mag_bsearch.py PARAMS LEVEL TAL GEAR [iters]: full play's thresholds for least mana with nobody falling, for a talent set."""
import bloodmodel as b, json, random, sys
b.P.update(json.load(open(sys.argv[1]))); lv=int(sys.argv[2]); b.P['tal']=json.loads(sys.argv[3]); b.P.update(json.loads(sys.argv[4]))
space=dict(tat=(.6,.95),lowat=(.45,.75),pt=(.6,1.01),pp=(.5,.95),deepat=(.6,1.01),rainat=(.6,.95),sacat=(.1,.6))
def score(ch):
  P=dict(b.P,**ch); s=[b.fight(lv,'full',x,P) for x in range(20)]
  return sum(v[0] for v in s)/20, sum(v[1] for v in s)/20
best={k:b.P[k] for k in space}; bm,bf=score(best); start=bm
R=random.Random(2)
for it in range(int(sys.argv[5]) if len(sys.argv)>5 else 60):
  ch=dict(best); k=R.choice(list(space)); lo,hi=space[k]
  ch[k]=round(min(hi,max(lo,ch[k]+R.gauss(0,.08))),3); m,f=score(ch)
  if f<=0.05 and m<bm: best,bm=ch,m
print(f"{sys.argv[3]} start {start:.3f} best {bm:.3f} ({start/bm*100:.0f}%)",json.dumps({k:best[k] for k in space if best[k]!=b.P[k]}))
