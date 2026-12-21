#!/bin/sh
P=$1
sh war_q.sh $P
echo "== tiers 60"; WARTI=15 WARNONE=15 WARP=$P python3 war_tiers.py 60 8
echo "== loophole"; LHL=20,30 LHP=4 python3 war_lh.py $P
