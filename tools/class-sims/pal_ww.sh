#!/bin/zsh
# pal_ww.sh: wrath waste at cap 4 vs Deep Wrath (6) vs a generation booster, Avenger and Defender, 30 and 60.
python3 -c "import json;d=json.load(open('pal_final3.json'));d.update(extra='pal_ww.json',dextra='pal_wwd.json',deepgain=0);print(json.dumps(d))" > pal_wwp.json
python3 -c "import json;d=json.load(open('pal_wwp.json'));d.update(deepgain=.3);print(json.dumps(d))" > pal_wwg.json
for pf in pal_wwp.json pal_wwg.json; do python3 gen_pal.py "$(cat $pf)"; echo "== $pf"
 for l in 30 60; do
  for x in none tdeepwpa tbedgepa tsteadpa; do
   t="{\"15\":\"$x\""; [ $l = 60 ] && t="$t,\"45\":\"tlgsenpa\",\"55\":\"tlgdaypa\""; t="$t}"; [ $x = none ] && t=$(echo $t | sed 's/"15":"none",\{0,1\}//')
   a=$(TALENTS="$t" FOCUS=crit SPEC=avenger CLASS=paladin ./pr2 pal $l 1 360 16 uncommon 5 0 brief full,lean3,lean5,late,latelean | awk '/%/{printf "%s %s  ",$1,$2}')
   d=$(TALENTS="$(echo $t | sed 's/tbedgepa/twidelpa/;s/tlgsenpa/tlguarpa/;s/tlgdaypa/tkeptvpa/')" FOCUS=crit SPEC=defender CLASS=paladin ./pr2 pal $l 1 360 16 uncommon 5 1 brief full,lean3,late | awk '/%/{printf "%s %s  ",$1,$2}')
   echo "$l $t | AV $a | DF $d"
  done
 done
done
