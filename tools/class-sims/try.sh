#!/bin/sh
# try.sh PARAMS [levels]
python3 gen.py "$1" || exit 1
for l in ${2:-10 20 30 40 50 60}; do echo "$l: $(./pr . $l 1 360 ${RUNS:-16} uncommon 5 0 brief | awk '/%/{printf "%s %s %s i%s | ",$1,$2,$3,$9} /base/{print $NF}')"; done
