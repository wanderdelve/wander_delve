#!/bin/zsh
# pal_dtier.sh PARAMS LEVELS: Defender tier 15 on 3 mobs that fight back: threat and damage taken per talent.
D=${PALDIR:-pal}
for l in ${=2}; do for t in none twidelpa tdeepwpa tsteadpa; do
 T="{\"45\":\"tlguarpa\",\"55\":\"tkeptvpa\"}"; [ $t != none ] && T="{\"15\":\"$t\",\"45\":\"tlguarpa\",\"55\":\"tkeptvpa\"}"
 printf "L%s %-9s " $l $t; TALENTS=$T FOCUS=crit SPEC=defender CLASS=paladin ./pr_pal2 $D $l 3 360 12 uncommon 5 1 brief full | awk '/%/{print $2, "taken", $NF}'; done; done
