g=open('gen.py').read()
def r(a,b):
    global g
    assert g.count(a)==1,(a,g.count(a)); g=g.replace(a,b)
r('"max":2,"amount":{"attackPower":P[\'cleave\']}}]','"max":2,"amount":{"attackPower":P[\'cleave\']}},{"type":"status","affects":"self","status":"sfreesla","when":[{"status":"twidexxx","on":"self"},{"targetsHitAtLeast":2}]}]')
r('[trig("cast",st("sfreesla"),abilities=["cleavwar"],atTargets=2)]','[{"type":"none"}]')
# Charge gives rage only when you haven't attacked in the last few seconds.
r('"kind":"charge"},rage(P[\'charger\'])]','"kind":"charge"},{**rage(P["charger"]),"when":[{"not":{"since":"attack","below":P["chargw"]}}]}]')
r('extra=None)','extra=None,chargw=5)')
open('gen.py','w').write(g)
