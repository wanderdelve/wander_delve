#!/bin/sh
# dsolo.sh: Destroyer's solo pace at its own kill time, best of crit and versatility, against 1.1 to 1.4 of the base line.
for x in "10 12.3 1.10" "20 14.9 1.20" "30 15.1 1.25" "40 15.3 1.30" "50 15.5 1.35" "60 15.6 1.40"; do set -- $x
 for f in crit versatility; do for t in '{}' '{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}' '{"15":"tquickxx","25":"tangryxx","45":"texposed","55":"trestlxx"}'; do FOCUS=$f TALENTS=$t ./pr . $1 1 $2 150 ${GEAR:-uncommon} 5 1 brief solo; done; done | awk -v l=$1 -v m=$3 '/%/{if($2>d)d=$2} /base/{b=$NF} END{printf "%s %.3f\n",l,d/b/m}'
done
