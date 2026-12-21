#!/bin/sh
# war_serr.sh SCALE LEVEL: build the package record at that Serrated trim and fight it (Destroyer, 60 s).
set -e
cd "$(dirname "$0")"
WAR_SERR=$1 python3 war_build.py >/dev/null
rm -rf war_pkgtest && mkdir -p war_pkgtest/main && cp -R main/rot main/stock-system war_pkgtest/main/ && cp -R low war_pkgtest/
cp ../packages/stock-system/records/classes/warrior.json war_pkgtest/main/stock-system/records/classes/
cd war_pkgtest
T=${T:-'{"15":"theavyxx","25":"tangryxx","35":"tdoublec","45":"texposed","55":"topenwxx"}'}
WAR_THREADS=2 TALENTS="$T" SPEC=destroyer FOCUS=crit BEFORE= nice ../war_pr . $2 1 60 50 worn 5 0 brief full 2>&1 | tail -2
