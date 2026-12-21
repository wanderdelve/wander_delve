import healmodel as h,json,itertools
h.P.update(json.load(open('life_talents.json'))); h.P.update(gvers=20)
T=[(15,['rising','fbark','sap']),(25,['clean','tithe','well']),(45,['late','seed','wind']),(55,['steady','qseason','downpour'])]
import os
for L in [int(x) for x in os.environ.get("LV","20 30 40 50 60").split()]:
  opts=[o for tl,o in T if tl<=L]
  best={}
  for combo in itertools.product(*opts):
    for rot in ('full','trim','lean'):
      P=dict(h.P,tal=combo,runs=20); s=[h.fight(L,rot,x,P) for x in range(20)]
      m=sum(v[0] for v in s)/20; f=sum(v[1] for v in s)/20
      if f<=.1 and (rot not in best or m<best[rot][0]): best[rot]=(m,combo)
  fm=best['full'][0]
  print(L,'full',round(fm,3),best['full'][1],'| lean',round(fm/best['lean'][0]*100),best['lean'][1],'| trim',round(fm/best['trim'][0]*100),best['trim'][1],flush=True)
