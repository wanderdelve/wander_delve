#!/bin/zsh
# pal_dt45.sh PARAMS LEVELS: Defender tiers 45 and 55 on 3 mobs that fight back: threat (damage) and taken per talent.
D=${PALDIR:-pal}
for l in ${=2}; do
 for t in none tretlipa tlguarpa trdyshpa; do T="{\"15\":\"twidelpa\",\"55\":\"tkeptvpa\"}"; [ $t != none ] && T="{\"15\":\"twidelpa\",\"45\":\"$t\",\"55\":\"tkeptvpa\"}"
  printf "L%s 45 %-9s " $l $t; TALENTS=$T FOCUS=crit SPEC=defender CLASS=paladin ./pr_pal2 $D $l 3 360 12 uncommon 5 1 brief full | awk '/%/{print $2, "taken", $NF}'; done
 [ $l -ge 55 ] && for t in none tkeptvpa ttwinvpa tstvowpa; do T="{\"15\":\"twidelpa\",\"45\":\"tlguarpa\"}"; [ $t != none ] && T="{\"15\":\"twidelpa\",\"45\":\"tlguarpa\",\"55\":\"$t\"}"
  printf "L%s 55 %-9s " $l $t; TALENTS=$T FOCUS=crit SPEC=defender CLASS=paladin ./pr_pal2 $D $l 3 360 12 uncommon 5 1 brief full | awk '/%/{print $2, "taken", $NF}'; done
done
