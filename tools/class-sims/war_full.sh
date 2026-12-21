#!/bin/sh
export WAR_THREADS=2
P=war_f2.json
echo "== pace"; WARQL=10,20 python3 war_qp.py $P
echo "== protector taken"; WARP=$P python3 war_ptaken.py 60 4 8; WARP=$P python3 war_ptaken.py 60 1 8
echo "== one target"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARP=$P python3 war_greedy.py destroyer $l 6; done
echo "== pack"; for l in 20 40 60; do echo "== destroyer $l"; WARPACK=4 WARP=$P python3 war_greedy.py destroyer $l 6; done
echo "== pack lean"; python3 war_packlean.py $P
echo "== area"; WARPK=1,2,3,4 WARP=$P python3 war_area.py 10 6; WARPK=1,2,3,4 WARP=$P python3 war_area.py 30 6; WARPK=2,3,4,5 WARP=$P python3 war_area.py 60 6
echo "== tiers"; WARNONE=15 WARP=$P python3 war_tiers.py 60 8; WARTI=15 WARP=$P python3 war_tiers.py 20 8; WARTI=45 WARP=$P python3 war_tiers.py 50 8; WARTI=15,25 WARP=$P python3 war_tiers.py 40 8
echo "== loophole"; python3 war_lh.py $P
