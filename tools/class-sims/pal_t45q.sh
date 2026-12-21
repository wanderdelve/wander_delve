#!/bin/zsh
# pal_t45q.sh PARAMS LEVELS: Avenger long and quest for each tier 45 talent, then tier 55 at 60 if T55=1.
for t in tlgsenpa tshsenpa tstsenpa; do printf "$t "; TA="{\"15\":\"tbedgepa\",\"45\":\"$t\",\"55\":\"tlgdaypa\"}" LV="$2" python3 pal_lq.py $1 | tr '\n' ' '; echo; done
[[ -n $T55 ]] && for t in tforkdpa tonelipa; do printf "$t "; TA="{\"15\":\"tbedgepa\",\"45\":\"tlgsenpa\",\"55\":\"$t\"}" LV=60 python3 pal_lq.py $1; done
