#!/bin/sh
# war_gear2.sh SPEC FIGHTSBACK TALENTS: full play at 60 in each gear focus, quest gear and epic+100, with pr2.
for g in uncommon epic+100; do for f in "" crit haste mastery versatility crit,haste; do printf '%-9s %-12s ' $g "${f:-even}"; TALENTS="$3" SPEC=$1 FOCUS=$f ./war_pr . 60 1 360 16 $g 5 $2 brief full | awk '/%/{printf "%s taken %s\n",$2,$NF}'; done; done
