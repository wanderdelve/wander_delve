#!/bin/sh
P=war_e1.json
python3 war_scale.py $P destroyer | tail -6
WARQS=destroyer WARQL=10,30,60 python3 war_qp.py $P
WARQS=protector WARQL=10,60 python3 war_qp.py $P
WARTI=15 WARNONE=15 WARP=$P python3 war_tiers.py 60 8
LHL=30 LHP=4 python3 war_lh.py $P
JABC="rage < 8" LHL=20 LHP=4 python3 war_lh2.py $P
