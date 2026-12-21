#!/bin/sh
WARTI=45 WARP=war_k.json python3 war_tiers.py 60 10; WARTI=45 WARP=war_k.json python3 war_tiers.py 50 10
python3 war_p8.py war_k.json
for l in 50 60 20; do echo "== destroyer $l"; WARPACK=4 WARP=war_k.json python3 war_greedy.py destroyer $l 8; done
