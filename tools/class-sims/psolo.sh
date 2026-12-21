#!/bin/sh
# psolo.sh PARAMS: Protector's solo pace, worn gear, mob fights back, base kill times, best of crit and versatility.
python3 gen.py "$(cat $1)" || exit 1
for x in "10 13.5" "15 15.75" "20 17.9" "30 18.9" "40 19.9" "50 20.9" "60 21.9"; do set -- $x
 for f in crit versatility; do FOCUS=$f SPEC=protector ./pr . $1 1 $2 200 ${GEAR:-uncommon} 5 1 brief solo; done | awk -v l=$1 '/%/{if($2>d)d=$2} /base/{b=$NF} END{printf "%s %.3f\n",l,d/b}'
done
