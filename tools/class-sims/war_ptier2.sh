#!/bin/sh
# war_ptier2.sh PARAMS: Protector's 25, 45 and 55 tiers at 60 on the built package record (so the talents only war_build.py writes count), one mob and four.
# Always Ready is played without pressing Block, and Reflex without pressing Dig In, since that's what they're for.
set -e
F='["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"]'
python3 -c "import json;f=json.loads('$F');json.dump({'nob':[a for a in f if a!='blockwar'],'nod':[a for a in f if a!='diginwar']},open('war_pt_rot.json','w'))"
python3 -c "import json;p=json.load(open('$1'));p['pextra']='war_pt_rot.json';print(json.dumps(p))" > war_pt_p.json
python3 gen.py "$(cat war_pt_p.json)" >/dev/null && python3 war_build.py >/dev/null
rm -rf war_pkgtest && mkdir -p war_pkgtest/main && cp -R main/rot main/stock-system war_pkgtest/main/ && cp -R low war_pkgtest/
cp ../packages/stock-system/records/classes/warrior.json war_pkgtest/main/stock-system/records/classes/
cd war_pkgtest
for pk in 1 4; do echo "pack $pk"; while read -r name rot t; do printf '  %-14s ' $name; TALENTS="$t" SPEC=protector FOCUS=versatility WAR_THREADS=2 nice ../war_pr . 60 $pk 360 16 uncommon 5 1 brief $rot | awk '/%/{printf "threat %s taken %s\n",$2,$NF}'; done <<'L'
base full {"15":"theavyxx","45":"taftersx"}
riposte full {"15":"triposte","45":"taftersx"}
bounce full {"15":"theavyxx","45":"tbounceb"}
alwaysready nob {"15":"theavyxx","45":"talwaysr"}
aftershock-nob nob {"15":"theavyxx","45":"taftersx"}
shortfuse full {"15":"theavyxx","45":"taftersx","55":"tshortfu"}
reflex nod {"15":"theavyxx","45":"taftersx","55":"treflexx"}
L
done
cd .. && rm -rf war_pkgtest
