#!/bin/zsh
cd ${0:a:h}; export SPINLV=10 TEARLV=20 SHIP=1 PR=./pr3 CLAWPOOL="energy > 0"
python3 dru_qrest4.py druid_final9.json > dru_f9_quest.txt 2>&1
for t in '{"15":"trelydru"}' '{"15":"tdclawdr","45":"towndru"}' '{"15":"tdclawdr","45":"tripwddr","55":"tleadwdr"}' '{"15":"tdclawdr","45":"tripwddr","55":"tendfdr"}' '{"15":"tdclawdr","45":"tripwddr","55":"thuntdr"}'; do echo "tal $t"; QTAL=$t python3 dru_qrest4.py druid_final9.json 60 | cut -d'|' -f1; done > dru_f9_qtal.txt 2>&1
echo done
