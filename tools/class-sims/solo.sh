#!/bin/sh
# Solo pace: worn gear, the mob fights back, for as long as a spec's kill should take. Against 1.1/1.2/1.4 of the base line.
for x in "10 12.3 1.10" "20 14.9 1.20" "30 15.1 1.25" "40 15.3 1.30" "50 15.5 1.35" "60 15.6 1.40"; do set -- $x
./pr . $1 1 $2 200 worn 5 1 brief solo | awk -v l=$1 -v m=$3 '/%/{d=$2} /base/{printf "solo %s: %.1f, target %.1f, ratio %.2f\n",l,d,$NF*m,d/$NF/m}'; done
