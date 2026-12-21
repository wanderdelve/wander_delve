#!/bin/sh
WARPK=2,3,4,5 WARP=war_m7.json python3 war_area.py 60 6
WARPK=1,2,3,4 WARP=war_m7.json python3 war_area.py 10 6
WARPK=1,2,3,4 WARP=war_m7.json python3 war_area.py 30 6
WARTI=15,45 WARP=war_m7.json python3 war_tiers.py 60 8
python3 war_p8.py war_m7.json
for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARPACK=4 WARP=war_m7.json python3 war_greedy.py destroyer $l 6; done
