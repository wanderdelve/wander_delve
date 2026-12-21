#!/bin/zsh
export PALDIR=pal_s PR=./pr_pal2
echo "== balance"; LV="10 20" TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' python3 pal_atune2.py pal_f8.json
echo "== area vs single"; N="1 2 3 4" ./pal_aoe.sh pal_f8.json ".2" "10"
echo "== single"; python3 pal_greedy.py pal_f8.json avenger "10"
echo "== pack"; MODE=pack python3 pal_greedy.py pal_f8.json avenger "10"
