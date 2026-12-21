#!/bin/zsh
# pal_rbt.sh PARAMS LEVELS: Avenger tier 15 on one mob and a pack of 4, wrath-limited Righteous Blow.
python3 gen_pal.py "$(cat $1)"; D=${PALDIR:-pal}
for l in ${=2}; do for n in 1 4; do r=full; [ $n = 4 ] && r=pack; for t in none tbedgepa tdeepwpa tsteadpa; do
 T="{\"45\":\"tlgsenpa\",\"55\":\"tlgdaypa\"}"; [ $t != none ] && T="{\"15\":\"$t\",\"45\":\"tlgsenpa\",\"55\":\"tlgdaypa\"}"
 printf "L%s n%s %-9s " $l $n $t; TALENTS=$T FOCUS=crit SPEC=avenger CLASS=paladin ./pr_pal2 $D $l $n 360 12 uncommon 5 0 full $r | sed -n 1,2p | tr '\n' ' ' | rg -o "^\S+\s+[0-9.]+|rblowpal [0-9%]+ \([0-9./a-z]+\)|fervrpal[^,]*" | tr '\n' ' '; echo; done; done; done
