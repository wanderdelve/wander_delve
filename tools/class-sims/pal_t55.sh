#!/bin/zsh
# pal_t55.sh PARAMS: Avenger's 55 tier at 60, one mob and 3 mobs, against no 55 talent.
D=${PALDIR:-pal}; python3 gen_pal.py "$(cat $1)" >/dev/null
for n in 1 3; do r=full; [ $n = 3 ] && r=pack; for t in none tlgdaypa tforkdpa tonelipa; do
 T="{\"15\":\"tbedgepa\",\"45\":\"tlgsenpa\"}"; [ $t != none ] && T="{\"15\":\"tbedgepa\",\"45\":\"tlgsenpa\",\"55\":\"$t\"}"
 printf "n%s %-9s " $n $t; TALENTS=$T FOCUS=crit SPEC=avenger CLASS=paladin ./pr_pal2 $D 60 $n 360 12 uncommon 5 0 brief $r | awk '/%/{print $2}'; done; done
