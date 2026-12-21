#!/bin/zsh
# pal_t45.sh PARAMS LEVELS: Avenger's 45 tier, one mob and a pack of 4, against no 45 talent.
D=${PALDIR:-pal}; python3 gen_pal.py "$(cat $1)" >/dev/null
for l in ${=2}; do for n in 1 4; do r=full; [ $n = 4 ] && r=pack; for t in none tshsenpa tlgsenpa tstsenpa; do
 T="{\"15\":\"tbedgepa\",\"55\":\"tlgdaypa\"}"; [ $t != none ] && T="{\"15\":\"tbedgepa\",\"45\":\"$t\",\"55\":\"tlgdaypa\"}"
 printf "L%s n%s %-9s " $l $n $t; TALENTS=$T FOCUS=crit SPEC=avenger CLASS=paladin ./pr_pal2 $D $l $n 360 12 uncommon 5 0 brief $r | awk '/%/{print $2}'; done; done; done
