#!/bin/zsh
# Final pass checks on fang_final_r.json: Spin vs Claw, both greedy curves, talent tiers single and pack.
cd ${0:a:h}; export SPINLV=10 TEARLV=20 PR=./pr2 FP=fang_final_r.json
python3 dru_spin.py '{}' "10 20 30 40 50 60" > dru_r_spin.txt 2>&1
RUNS=8 python3 dru_pcurve.py fang_final_r.json "10 20 30 40 50 60" > dru_r_curve.txt 2>&1
python3 -c "import json;d=json.load(open('fang_final_r.json'));d['pk']=1;json.dump(d,open('dru_r_pk.json','w'))"
for L in 20 50 60; do echo "single $L"; python3 dru_tal.py $L haste 1; echo "pack4 $L"; FP=dru_r_pk.json python3 dru_tal.py $L haste 4; done > dru_r_tal.txt 2>&1
