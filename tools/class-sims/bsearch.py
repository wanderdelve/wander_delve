import bloodmodel as b, json, random, sys
base=json.load(open(sys.argv[1])); lv=int(sys.argv[2]); b.P.update(base)
space=dict(tat=(.6,.95),lowat=(.45,.75),pt=(.6,1.01),pp=(.5,.95),deepat=(.6,1.01),rainat=(.6,.95),rainn=(2,4),sacat=(.1,.5))
def score(ch):
  P=dict(b.P,**ch,runs=20); s=[b.fight(lv,'full',x,P) for x in range(20)]
  m=sum(v[0] for v in s)/20; f=sum(v[1] for v in s)/20
  return m,f
best={k:b.P[k] for k in space}; bm,bf=score(best); print('start',round(bm,3),bf)
R=random.Random(1)
for it in range(int(sys.argv[3]) if len(sys.argv)>3 else 150):
  ch=dict(best); k=R.choice(list(space)); lo,hi=space[k]
  ch[k]=R.randint(lo,hi) if isinstance(lo,int) else round(min(hi,max(lo,ch[k]+R.gauss(0,.08))),3)
  m,f=score(ch)
  if f<=0.05 and m<bm: best,bm=ch,m; print(it,round(m,3),f,{k:ch[k]})
print(json.dumps(best))
