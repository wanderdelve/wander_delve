#!/bin/sh
# gear.sh TIER LEVELS: each rotation in each gear focus, long fight, against the even split.
for l in $2; do for f in "" crit haste mastery versatility; do printf '%-13s %3s %-12s ' "$1" $l "${f:-even}"; FOCUS=$f ./pr . $l 1 360 24 $1 5 0 brief full,lean,trim | awk '/%/{printf "%s %s %s i%s| ",$1,$2,$3,$9} END{print ""}'; done; done
