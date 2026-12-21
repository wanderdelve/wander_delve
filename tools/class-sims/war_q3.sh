#!/bin/sh
P=$1
sh war_q.sh $P
echo "== tiers 60"; WARTI=15 WARNONE=15 WARP=$P python3 war_tiers.py 60 8
echo "== tiers 40"; WARTI=15 WARNONE=15 WARP=$P python3 war_tiers.py 40 8
