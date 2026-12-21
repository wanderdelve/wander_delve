#!/bin/zsh
export PALDIR=pal_s PR=./pr_pal2
echo "== tiers f5"; ./pal_rbt.sh pal_f5.json "30 60"
python3 -c "import json;d=json.load(open('pal_f5.json'));d['steadyx']=0.85;json.dump(d,open('pal_s85.json','w'))"
echo "== steady .85"; ./pal_rbt.sh pal_s85.json "30 60" | rg "none|tsteadpa"
echo "== area vs single"; N="1 2 3 4 5 8" ./pal_aoe.sh pal_f5.json ".2" "20 60"
