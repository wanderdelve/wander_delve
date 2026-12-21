g=open('gen.py').read()
def r(a,b):
    global g
    assert g.count(a)==1,(a,g.count(a)); g=g.replace(a,b)
r('"dealsLeft":P[\'openw\'],','"dealsLeft":P[\'openw\'],"keeps":True,')
r('"full":["wcryxwar",','"full":["wcryxwar","angry",')
r('"solo":["chargwar",','"solo":["angry","chargwar",')
r('            elif a=="warp":','            elif a=="angry": L.append(u("swindwar","has(tangryxx) && rage < 70"))\n            elif a=="warp":')
open('gen.py','w').write(g)
