#!/bin/zsh
# Full Mage run on the shipped record, 2026-12-20. Chain A: the engine sim (one pr2 at a time). Chain B: the heal model.
cd ${0:A:h}; export SHIP=1; PF=${PF:-ele_final10.json}; BF=${BF:-blood_final7.json}; O=${O:-f10}
(
 MAGDIR=md_f_tune python3 mag_tune.py $PF > mag_${O}_tune.out 2>&1
 DIST=30 MAGDIR=md_f_q python3 mag_quest2.py $PF "10 20 30 40 50 60" > mag_${O}_quest.out 2>&1
 ECYC=$(python3 -c "import re,json;print(json.dumps({l.split()[0]:float(re.search(r'cycle ([\d.]+)',l).group(1)) for l in open('mag_${O}_quest.out') if 'cycle' in l}))") DIST=30 MAGDIR=md_f_bq python3 mag_bquest2.py $PF "10 20 30 40 50 60" > mag_${O}_bquest.out 2>&1
 MAGDIR=md_f_gs python3 mag_greedy.py $PF > mag_${O}_gsolo.out 2>&1
 PACK=4 MAGDIR=md_f_gp python3 mag_greedy.py $PF > mag_${O}_gpack.out 2>&1
 MAGDIR=md_f_ti python3 mag_tiers.py $PF > mag_${O}_tiers.out 2>&1
 LV="10 20 30 40 50 60" MAGDIR=md_f_ao python3 mag_aoe.py $PF > mag_${O}_aoe.out 2>&1
 MAGDIR=md_f_pl python3 mag_packlean.py $PF mag_${O}_gsolo.out > mag_${O}_packlean.out 2>&1
 PACK=1 SECS=360 RUNS=8 LV="20 40 60" MAGDIR=md_f_lp python3 mag_prot.py $PF '{}' mag_loop.json > mag_${O}_loop.out 2>&1
 echo done > mag_${O}_A.done
) &
(
 python3 mag_bnormal.py $BF > mag_${O}_bnormal.out 2>&1
 for m in "" blanket late; do python3 mag_bmodes.py $BF "$m" > mag_${O}_bmodes_${m:-expert}.out 2>&1; done
 python3 mag_btal.py $BF > mag_${O}_btal.out 2>&1
 python3 mag_bfinal.py $BF > mag_${O}_bfinal.out 2>&1
 echo done > mag_${O}_B.done
) &
wait
