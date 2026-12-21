#!/bin/zsh
# pal_mgear.sh PARAMS LEVELS: each gear focus, quest gear and epic+100, best talents, both specs.
D=${PALDIR:-pal}; python3 gen_pal.py "$(cat $1)" >/dev/null
for l in ${=2}; do for tier in uncommon epic+100; do
 for f in crit haste versatility mastery; do
  a=$(TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' FOCUS=$f SPEC=avenger CLASS=paladin ./pr_pal2 $D $l 1 360 12 $tier 5 0 brief full | awk '/%/{print $2}')
  d=$(TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' FOCUS=$f SPEC=defender CLASS=paladin ./pr_pal2 $D $l 3 360 12 $tier 5 1 brief full | awk '/%/{print $2, $NF}')
  echo "L$l $tier $f avenger $a defender $d"
 done; done; done
