#!/bin/sh
# war_pbal.sh PARAMS: Protector with its best talents at each level, versatility gear: full against the base line, lean and trim shares.
python3 gen.py "$(cat $1)" || exit 1
for x in '10 {}' '15 {"15":"theavyxx"}' '20 {"15":"theavyxx"}' '30 {"15":"theavyxx"}' '40 {"15":"theavyxx"}' '50 {"15":"theavyxx","45":"taftersx"}' '60 {"15":"theavyxx","45":"taftersx"}'; do
 l=${x%% *}; t=${x#* }
 TALENTS="$t" SPEC=protector FOCUS=versatility ./war_pr . $l 1 360 16 uncommon 5 1 brief full,lean,trim | awk -v l=$l '/^full/{f=$2;tf=$NF} /^lean/{le=$3;tl=$NF} /^trim/{tr=$3} /base/{printf "%s full/base %.3f lean %s trim %s leantaken %.2f\n",l,f/$NF,le,tr,tl/tf}'
done
