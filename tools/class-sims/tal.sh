#!/bin/sh
# tal.sh LEVEL [names]: each build's damage at a level.
while read -r t; do printf '%-70s ' "$t"; TALENTS="$t" ./pr . $1 1 360 16 uncommon 5 0 brief | awk '/%/{printf "%s %s %s | ",$1,$2,$3} END{print ""}'; done <<'X'
{}
{"15":"theavyxx"}
{"15":"tquickxx"}
{"25":"tangryxx"}
{"45":"texposed"}
{"55":"topenwxx"}
{"55":"trestlxx"}
{"15":"tquickxx","25":"tangryxx","45":"texposed","55":"topenwxx"}
{"15":"tquickxx","25":"tangryxx","45":"texposed","55":"trestlxx"}
{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}
X
