#!/bin/sh
O=hobblwar,gpounwar,sslamwar,blockwar,jabxxwar,disarwar,hitbkwar,chargwar,diginwar,wcryxwar
for w in 1.5 3; do echo "== group threat, dealers 15 ft back, wait $w"; WAIT=$w WAR_BACK=15 WARP=war_l.json python3 war_tank.py 60 $O 100; done
echo "== one target"; for l in 50 60; do echo "== destroyer $l"; WARP=war_l.json python3 war_greedy.py destroyer $l 10; done
echo "== pack"; for l in 50 60; do echo "== destroyer $l"; WARPACK=4 WARP=war_l.json python3 war_greedy.py destroyer $l 8; done
