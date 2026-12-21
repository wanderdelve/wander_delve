g=open('gen.py').read()
a='("twidexxx","Wide Arc",[{"type":"none"}])'
assert g.count(a)==1
g=g.replace(a,'("twidexxx","Wide Arc",[trig("dealDamage",st("sfreesla"),abilities=["cleavwar"],hit="others")])')
open('gen.py','w').write(g)
