#!/bin/zsh
while pgrep -f "pal_greedy.py pal_final3.json avenger" >/dev/null; do sleep 10; done
O=$(python3 -c "
lines=[l for l in open('pal_ag.out') if ':' in l]
print(';'.join(l.split(':')[0]+':'+','.join(x.split()[0] for x in l.split(':')[1].split(',')[1:]) for l in lines))")
echo "$O"
python3 pal_pack.py pal_final3.json avenger "$O" 4
echo "== defender auto"
echo '{"none":[["renewpal","health < 1"]]}' > pal_gx.json
python3 gen_pal.py "$(python3 -c "import json;d=json.load(open('pal_final3.json'));d['dextra']='pal_gx.json';print(json.dumps(d))")"
for l in 10 20 30 40 50 60; do echo "$l $(TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' FOCUS=crit SPEC=defender CLASS=paladin ./pr2 pal $l 1 360 16 uncommon 5 1 brief full,none | awk '/%/{printf "%s %s taken %s | ",$1,$3,$NF}')"; done
echo "== wrath waste"
./pal_ww.sh
