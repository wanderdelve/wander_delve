#!/bin/sh
P=war_o.json
echo "== pack lean"; python3 war_packlean.py $P
echo "== area"; WARPK=2,3,4,5 WARP=$P python3 war_area.py 60 6; WARPK=1,2,3,4 WARP=$P python3 war_area.py 10 6; WARPK=1,2,3,4 WARP=$P python3 war_area.py 30 6
echo "== tiers"; WARP=$P python3 war_tiers.py 60 10; WARTI=15 WARP=$P python3 war_tiers.py 20 10; WARTI=45 WARP=$P python3 war_tiers.py 50 10; WARTI=15 WARP=$P python3 war_tiers.py 40 10
echo "== one target"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARP=$P python3 war_greedy.py destroyer $l 10; done
echo "== pack"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARPACK=4 WARP=$P python3 war_greedy.py destroyer $l 6; done
