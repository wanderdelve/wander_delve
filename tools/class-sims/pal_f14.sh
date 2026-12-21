#!/bin/zsh
export PALDIR=pal_s PR=./pr_pal2
echo "== quest"; python3 pal_quest2.py pal_f14.json
echo "== area"; N="1 2 3" ./pal_aoe.sh pal_f14.json ".17" "10 20 30 60"
echo "== avenger"; TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' python3 pal_atune2.py pal_f14.json
echo "== defender"; TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' python3 pal_dchk2.py pal_f14.json
echo "== taken"; ./pal_dpack.sh pal_f14.json "rshield=24" "60"
