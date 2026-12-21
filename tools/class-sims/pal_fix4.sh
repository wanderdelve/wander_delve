#!/bin/zsh
P=pal_f4.json
echo "== avenger single"; python3 pal_greedy.py $P avenger "10 20 30 40 50 60"
echo "== avenger pack 4"; MODE=pack python3 pal_greedy.py $P avenger "10 20 30 40 50 60"
echo "== defender pack 4"; PACKN=4 python3 pal_greedy.py $P defender "10 20 30 40 50 60"
echo "== area vs single basics"; ./pal_aoe.sh $P ".2" "20 30 60"
echo "== balance"; ./pal_fix1.sh $P
