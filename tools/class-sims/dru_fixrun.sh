#!/bin/zsh
# Fang fix pass: greedy curve on both fights, quest pace, talent tiers single and pack, all on fang_fix3.json and ./pr2.
cd ${0:a:h}
export FP=fang_fix3.json PR=./pr2
RUNS=8 python3 dru_pcurve.py fang_fix3.json "10 20 30 40 50 60" > dru_fix_curve.txt 2>&1
for L in 10 20 30 40 50 60; do
  T=$(python3 -c "import json;print(json.dumps({k:v for k,v in {'15':'tdclawdr','45':'tripwddr','55':'tleadwdr'}.items() if int(k)<=$L}))")
  python3 dru_quest.py $L "[[\"quest\",$T]]"
done > dru_fix_quest.txt 2>&1
for L in 20 50 60; do echo "single $L"; python3 dru_tal.py $L haste 1; done > dru_fix_tal.txt 2>&1
FP=dru_fix3_pk.json
python3 -c "import json;d=json.load(open('fang_fix3.json'));d['pk']=1;json.dump(d,open('dru_fix3_pk.json','w'))"
for L in 20 50 60; do echo "pack4 $L"; FP=dru_fix3_pk.json python3 dru_tal.py $L haste 4; done >> dru_fix_tal.txt 2>&1
