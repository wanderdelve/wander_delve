#!/bin/sh
# war_tal8.sh LEVEL SPEC FOCUS FIGHTSBACK PACK ROTS RUNS: like war_tal.sh with fewer runs.
while read -r t; do printf '%-60s ' "$t"; TALENTS="$t" SPEC=$2 FOCUS=$3 ./pr . $1 $5 360 $7 uncommon 5 $4 brief $6 | awk '/%/{printf "%s %s taken %s | ",$1,$2,$NF} END{print ""}'; done
