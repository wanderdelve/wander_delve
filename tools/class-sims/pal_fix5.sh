#!/bin/zsh
P=pal_f4.json; export PR=./pr_pal2
echo "== avenger pack 4"; MODE=pack python3 pal_greedy.py $P avenger "10 20 30 40 50 60"
echo "== defender pack 4"; PACKN=4 python3 pal_greedy.py $P defender "10 20 30 40 50 60"
echo "== balance"; ./pal_fix1.sh $P
echo "== defender pack taken"; ./pal_dpack.sh $P "rshield=24" "30 60"
echo "== defender vs avenger threat"; python3 pal_thr2.py $P
echo "== group L60 pack 4"; FROM=3 python3 pal_tank.py $P 60 hstrkpal,swdefpal,rblowpal,rshldpal,unbrkpal 40 4
echo "== avenger pack 8 L30"; N="8" ./pal_aoe.sh $P ".2" "30"
