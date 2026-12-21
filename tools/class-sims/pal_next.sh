#!/bin/zsh
P=pal_f5.json; export PR=./pr_pal2
echo "== balance"; TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' python3 pal_atune2.py $P
echo "== tier 15"; ./pal_rbt.sh $P "20 30 60"
echo "== avenger single"; python3 pal_greedy.py $P avenger "10 20 30 40 50 60"
echo "== avenger pack 4"; MODE=pack python3 pal_greedy.py $P avenger "10 20 30 40 50 60"
for l in 30 60; do for n in 3 4; do echo "== group L$l pack $n"; python3 pal_tank.py $P $l hstrkpal,swdefpal,rblowpal,rshldpal,unbrkpal 40 $n; done; done
