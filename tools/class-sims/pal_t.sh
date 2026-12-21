#!/bin/zsh
export PALDIR=pal_t PR=./pr_pal2
echo "== avenger tiers"; ./pal_rbt.sh pal_final6.json "30 60"
echo "== defender tiers"; python3 gen_pal.py "$(cat pal_final6.json)"; ./pal_dtier.sh pal_final6.json "30 60"
echo "== pack loopholes"; python3 gen_pal.py "$(python3 -c "import json;d=json.load(open('pal_final6.json'));d['extra']='pal_lh.json';print(json.dumps(d))")"
for l in 20 30 60; do printf "L%s: " $l; TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' FOCUS=crit SPEC=avenger CLASS=paladin ./pr_pal2 pal_t $l 4 360 12 uncommon 5 0 brief pack,p_nosmite,p_nosent,p_noring,p_norb,p_noferv,p_rbfirst,p_smitefirst | awk '/%/{printf "%s %s  ",$1,$3} END{print ""}'; done
