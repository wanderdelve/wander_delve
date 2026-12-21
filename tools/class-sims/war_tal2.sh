#!/bin/sh
# war_tal.sh LEVEL SPEC FOCUS FIGHTSBACK [PACK] [ROTS]: each talent build from stdin, one JSON per line.
while read -r t; do printf '%-80s ' "$t"; TALENTS="$t" SPEC=$2 FOCUS=$3 ./war_pr . $1 ${5:-1} 360 16 uncommon 5 $4 brief ${6:-full} | awk '/%/{printf "%s %s taken %s | ",$1,$2,$NF} END{print ""}'; done
