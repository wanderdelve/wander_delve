#!/bin/zsh
# pal_dpack.sh PARAMS 'KEY=V ...' LEVELS: Defender on a pack of 4 that fights back: full, lean, and full without each of Raised Shield and Unbroken.
for kv in ${=2}; do k=${kv%%=*}; v=${kv#*=}
 PALDIR=pal_s2 python3 gen_pal.py "$(python3 -c "import json;d=json.load(open('$1'));d['$k']=$v;print(json.dumps(d))")"
 for l in ${=3}; do printf "%s L%s: " $kv $l; TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' FOCUS=crit SPEC=defender CLASS=paladin ${PR:-./pr2} pal_s2 $l 4 360 10 uncommon 5 1 brief full,lean,nors,nounb | awk '/%/{printf "%s %s tk %s  ",$1,$3,$NF} END{print ""}'; done; done
