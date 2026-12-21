#!/bin/zsh
# Full run on druid_final8, measured on the shipped record (SHIP=1, ./pr3), one process at a time.
cd ${0:a:h}; export SPINLV=10 TEARLV=20 SHIP=1 PR=./pr3
RUNS=8 python3 dru_pcurve.py druid_final8.json "10 20 30 40 50 60" > dru_f8_curve.txt 2>&1
for L in 20 50 60; do echo "single $L"; RUNS=16 FP=druid_final8.json python3 dru_tal2.py $L haste 1; echo "pack4 $L"; RUNS=16 FP=dru_pk8.json python3 dru_tal2.py $L haste 4; done > dru_f8_tal.txt 2>&1
FP=druid_final8.json python3 dru_spin.py '{}' "20 40 60" > dru_f8_spin.txt 2>&1
python3 dru_loop.py druid_final8.json "30 60" > dru_f8_loop.txt 2>&1
FP=druid_final8.json python3 dru_gear.py > dru_f8_gear.txt 2>&1
export CLAWPOOL="energy > 0"
python3 dru_qrest4.py druid_final8.json > dru_f8_quest.txt 2>&1
for L in 30 60; do for t in '{"15":"tdclawdr"}' '{"15":"tfreshdr"}' '{"15":"trelydru"}' '{"15":"tdclawdr","45":"tripwddr"}' '{"15":"tdclawdr","45":"twidewdr"}' '{"15":"tdclawdr","45":"towndru"}' '{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}' '{"15":"tdclawdr","45":"tripwddr","55":"tendfdr"}' '{"15":"tdclawdr","45":"tripwddr","55":"thuntdr"}'; do
  python3 -c "import json,sys;t=json.loads(sys.argv[1]);sys.exit(0 if all(int(k)<=$L for k in t) else 1)" $t || continue
  echo "tal $t"; QTAL=$t python3 dru_qrest4.py druid_final8.json $L | cut -d'|' -f1
done; done > dru_f8_qtal.txt 2>&1
echo done > dru_f8_done.txt
