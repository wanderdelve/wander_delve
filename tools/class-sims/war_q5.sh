#!/bin/sh
P=$1
sh war_q.sh $P
echo "== tiers 60"; WARTI=15,25,45,55 WARNONE=15 WARP=$P python3 war_tiers.py 60 8
echo "== tiers 40"; WARTI=15 WARNONE=15 WARP=$P python3 war_tiers.py 40 8
echo "== loophole"; LHL=20,30,40,50,60 python3 war_lh.py $P
echo "== pack lean"; python3 war_packlean.py $P
echo "== area"; WARPK=1,2,3,4 WARP=$P python3 war_area.py 10 6; WARPK=1,2,3,4 WARP=$P python3 war_area.py 30 6; WARPK=2,3,4,5 WARP=$P python3 war_area.py 60 6
echo "== one target"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARP=$P python3 war_greedy.py destroyer $l 6; done
echo "== protector"; for l in 10 60; do WARP=$P python3 war_ptaken.py $l 4 6; done
