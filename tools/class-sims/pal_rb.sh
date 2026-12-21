#!/bin/zsh
# pal_rb.sh 'DELTA_JSON ...' LEVELS: Avenger full with Bright Edge and with Deep Wrath, per delta.
for v in ${=1}; do python3 gen_pal.py "$(python3 -c "import json;d=json.load(open('pal_final4.json'));d.update(json.loads('$v'));print(json.dumps(d))")"
 for l in ${=2}; do for t in tbedgepa tdeepwpa; do printf "%s L%s %s: " $v $l $t; TALENTS="{\"15\":\"$t\",\"45\":\"tlgsenpa\",\"55\":\"tlgdaypa\"}" FOCUS=crit SPEC=avenger CLASS=paladin ./pr_pal2 pal $l 1 360 8 uncommon 5 0 full full | sed -n 1,2p | awk 'NR==1{printf "%s ",$2} NR==2{print}' | rg -o '^[0-9.]+ |rblowpal [0-9%]+ \([0-9./a-z]+\)' | tr '\n' ' '; echo; done; done; done
