#!/bin/zsh
# pal_aoe.sh PARAMS SWEEPS LEVELS: full (single-target list) against the pack rotation, on 1 to 4 enemies.
for sw in ${=2}; do PALDIR=${PALDIR:-pal} python3 gen_pal.py "$(python3 -c "import json;d=json.load(open('$1'));d['sweep']=$sw;print(json.dumps(d))")"
 for l in ${=3}; do for n in ${=N:-1 2 3 4}; do
  printf "sweep %s L%s n%s: " $sw $l $n; TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' FOCUS=crit SPEC=avenger CLASS=paladin ${PR:-./pr2} ${PALDIR:-pal} $l $n 360 12 uncommon 5 0 brief full,pack | awk '/%/{printf "%s %s %s  ",$1,$2,$3} END{print ""}'
 done; done; done
