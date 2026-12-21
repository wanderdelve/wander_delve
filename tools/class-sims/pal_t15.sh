#!/bin/zsh
# pal_t15.sh PARAMS LEVELS: Avenger long and quest per tier 15 talent (and none), then Defender tier 15 damage on 3 mobs if DEF=1.
for t in none tbedgepa tdeepwpa tsteadpa; do
 T='{"45":"tlgsenpa","55":"tlgdaypa"}'; [ $t != none ] && T="{\"15\":\"$t\",\"45\":\"tlgsenpa\",\"55\":\"tlgdaypa\"}"
 printf "%-9s " $t; TA=$T LV="$2" python3 pal_lq.py $1 | sed 's/ ratio.*(/ (/' | tr '\n' ' '; echo; done
[[ -n $DEF ]] && PALDIR=pal_s zsh pal_dtier.sh $1 "$2"
