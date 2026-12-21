#!/bin/zsh
# Spin-at-10 pass: Wide Wounds options at 50 and 60 (pack and single), then quest pace, then both curves.
cd ${0:a:h}; export SPINLV=10 TEARLV=20 PR=./pr2
for w in 0 2 4; do
  python3 -c "import json;d=json.load(open('fang_s5.json'));d['widex']=$w;json.dump(d,open('dru_s5_w.json','w'));d['pk']=1;json.dump(d,open('dru_s5_wpk.json','w'))"
  echo "widex $w"
  for L in 50 60; do
    C='[["none",{},{}],["Wide Wounds",{"45":"twidewdr"},{}],["Rip Wide",{"45":"tripwddr"},{"rot":"rip"}],["One Wound",{"45":"towndru"},{"rot":"own"}]]'
    echo "single $L"; C=$C FP=dru_s5_w.json python3 dru_tal.py $L haste 1
    echo "pack4 $L"; C=$C FP=dru_s5_wpk.json python3 dru_tal.py $L haste 4
  done
done > dru_s5_tal.txt 2>&1
FP=fang_s5.json python3 dru_q2.py '{}' > dru_s5_quest.txt 2>&1
RUNS=8 python3 dru_pcurve.py fang_s5.json "10 20 30 40 50 60" > dru_s5_curve.txt 2>&1
