#!/bin/sh
for P in war_d1.json war_d2.json; do
echo "== $P"
WARTI=15 WARNONE=15 WARP=$P python3 war_tiers.py 60 8
LHL=30,40 LHP=4 python3 war_lh.py $P
LHL=20 python3 war_lh.py $P
done
WARQS=destroyer WARQL=10,30,60 python3 war_qp.py war_d2.json
