#!/bin/sh
# war_final_checks.sh PARAMS: every recheck for the fix pass, one after another (gen.py can't run twice at once).
P=$1
echo "== cooldowns at 60"; WARP=$P python3 war_cdlean.py 60 12
echo "== area"; for l in 10 30 40 60; do WARP=$P python3 war_area.py $l 8; done
echo "== tiers"; WARP=$P python3 war_tiers.py 60 12; WARTI=15,55 WARP=$P python3 war_tiers.py 20 12; WARTI=45 WARP=$P python3 war_tiers.py 50 12
echo "== protector taken"; for pk in 1 3 4; do echo "pack $pk"; WARP=$P python3 war_ptaken.py 60 $pk 16; done
echo "== pack of 8"; python3 war_p8.py $P
echo "== protector pace"; WARP=$P sh war_pace.sh | sed -n 9,15p
echo "== group threat, wait 1.5 then 3"; for w in 1.5 3; do WAIT=$w WARP=$P python3 war_tank.py 60 hobblwar,gpounwar,sslamwar,blockwar,jabxxwar,disarwar,hitbkwar,chargwar,diginwar,wcryxwar 100; done
echo "== destroyer greedy, one target"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARP=$P python3 war_greedy.py destroyer $l 12; done
echo "== destroyer greedy, pack of 4"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARPACK=4 WARP=$P python3 war_greedy.py destroyer $l 8; done
