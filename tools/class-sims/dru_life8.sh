#!/bin/zsh
# Life full run in the heal model, with the shipped record's Harvest stand-ins (life_ship.json).
cd ${0:a:h}; export LF=life_ship.json
python3 dru_gg.py '{}' > dru_l8_gg.txt 2>&1
for m in skilled blanket late; do echo "mode $m"; python3 dru_lcurve2.py $m "10 20 30 40 50 60"; done > dru_l8_curve.txt 2>&1
for L in 20 30 50 60; do python3 dru_ltal.py $L; done > dru_l8_tal.txt 2>&1
echo done > dru_l8_done.txt
