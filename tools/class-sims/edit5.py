import re
g=open('gen.py').read()
a='[dmg(P[\'cleave\']),{"type":"damage","affects":"enemies","around":"target","radius":10,"max":2,"amount":{"attackPower":P[\'cleave\']}}'
assert g.count(a)==1
g=g.replace(a,'[{"type":"damage","affects":"enemies","around":"target","radius":10,"max":3,"amount":{"attackPower":P[\'cleave\']}}')
open('gen.py','w').write(g)
