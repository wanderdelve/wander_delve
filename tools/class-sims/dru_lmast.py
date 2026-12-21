"""dru_lmast.py: Life mastery rough pass. Gear value (breaking point, 60 s, and mana share) per stat; play warp (blanket vs skilled); breaking-point shares."""
import os; os.environ.setdefault('SECS','60')
import json,sys,dru_break as b,healmodel as h
K=float(sys.argv[1]) if len(sys.argv)>1 else 1.0
base=dict(h.P); X=17.86
def bp(L,rot,stats):
    h.P.clear(); h.P.update(base,gvers=0,gcrit=0,ghaste=0,gmast=0,mastk=K); h.P.update(stats); return b.bp(L,rot)
for L in (30,60):
    st={s:bp(L,'full',{s:X}) for s in ('gvers','gcrit','ghaste','gmast')}; top=max(st.values())
    print(L,"gear (full, breaking point):",", ".join(f"{k[1:]} {v/top*100:.0f}" for k,v in st.items()),flush=True)
    for g in ('gvers','gmast'):
        f=bp(L,'full',{g:X}); print(L,g[1:],"gear shares: reduced",f"{bp(L,'trim',{g:X})/f*100:.0f}%, lean {bp(L,'lean',{g:X})/f*100:.0f}%, blanket-mode full {bp(L,'full',{g:X,'mode':'blanket'})/f*100:.0f}%",flush=True)
