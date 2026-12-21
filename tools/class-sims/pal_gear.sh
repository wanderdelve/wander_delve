#!/bin/zsh
# pal_gear.sh: each gear focus at 60, quest gear and epic+100, best talents, with ./pr2.
for tier in uncommon epic+100; do
 for f in "" crit haste versatility mastery; do
  a=$(TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' FOCUS=$f SPEC=avenger CLASS=paladin ./pr_pal2 ${PALDIR:-pal} 60 1 360 16 $tier 5 0 brief full | awk '/%/{print $2}')
  d=$(TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' FOCUS=$f SPEC=defender CLASS=paladin ./pr_pal2 ${PALDIR:-pal} 60 1 360 16 $tier 5 1 brief full | awk '/%/{print $2, $NF}')
  echo "$tier ${f:-even} avenger $a defender $d"
 done
done
