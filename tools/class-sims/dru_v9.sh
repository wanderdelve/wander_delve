#!/bin/zsh
cd ${0:a:h}; export SPINLV=10 TEARLV=20 SHIP=1 PR=./pr3
C='[["none",{},{}],["Wide Wounds",{"45":"twidewdr"},{}],["Rip Wide",{"45":"tripwddr"},{"rot":"rip"}],["One Wound",{"45":"towndru"},{"rot":"own"}]]'
for L in 50 60; do echo "single $L"; RUNS=16 C=$C FP=druid_final9.json python3 dru_tal2.py $L haste 1; done
echo "pack 60, Tear in full"; RUNS=16 PDROP=zzz C=$C FP=dru_pk9.json python3 dru_tal2.py 60 haste 4
C='[["none",{},{}],["Lead Wolf",{"55":"tleadwdr"},{}],["Endless Frenzy",{"55":"tendfdr"},{}],["Hunt as One",{"55":"thuntdr"},{"rot":"hunt"}]]'
echo "pack 60 tier 55"; RUNS=16 C=$C FP=dru_pk9.json python3 dru_tal2.py 60 haste 4
FP=druid_final9.json RUNS=10 python3 dru_spin.py '{}' "60"
PACKS=4 RUNS=8 python3 dru_pcurve.py druid_final9.json "60"
rm -f dru_tal2_*.json; echo done
