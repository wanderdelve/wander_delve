#!/bin/sh
# war_full2.sh PARAMS: the full Warrior run of 2026-12-20, one step after another, at most 2 threads.
export WAR_THREADS=2
P=$1
O=hobblwar,gpounwar,sslamwar,blockwar,jabxxwar,disarwar,hitbkwar,chargwar,diginwar,wcryxwar
echo "== quest pace"; python3 war_qp2.py $P
echo "== quest pace by Destroyer talent"
for b in '{"15":"tquickxx","25":"tangryxx","45":"texposed","55":"topenwxx"}' '{"15":"twidexxx","25":"tangryxx","45":"texposed","55":"topenwxx"}' '{"15":"theavyxx","25":"tfightxx","45":"texposed","55":"topenwxx"}' '{"15":"theavyxx","25":"tangryxx","45":"tsetupxx","55":"topenwxx"}' '{"15":"theavyxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}' '{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"trestlxx"}'; do echo "$b"; WARQB="$b" WARQS=destroyer WARQL=30,60 python3 war_qp2.py $P; done
echo "== destroyer long fight prefixes"; sh war_dall.sh $P
echo "== destroyer greedy, one target"; for l in 10 20 30 40 50 60; do echo "== destroyer $l"; WARP=$P python3 war_greedy.py destroyer $l 6; done
echo "== destroyer greedy, pack of 4"; for l in 20 40 60; do echo "== destroyer $l"; WARPACK=4 WARP=$P python3 war_greedy.py destroyer $l 6; done
echo "== protector balance"; sh war_pbal3.sh $P
echo "== destroyer tiers"; WARNONE=15 WARP=$P python3 war_tiers.py 60 8; WARTI=15 WARP=$P python3 war_tiers.py 20 8; WARTI=15,25 WARP=$P python3 war_tiers.py 30 8; WARTI=25 WARP=$P python3 war_tiers.py 40 8; WARTI=45 WARP=$P python3 war_tiers.py 50 8
echo "== protector tiers at 60, one mob then four"
python3 gen.py "$(cat $P)" >/dev/null
for pk in 1 4; do printf '%s\n' '{"15":"theavyxx","45":"taftersx"}' '{"15":"triposte","45":"taftersx"}' '{"15":"twidexxx","45":"taftersx"}' '{"15":"theavyxx","25":"tlowswee","45":"taftersx"}' '{"15":"theavyxx","25":"tcalledx","45":"taftersx"}' '{"15":"theavyxx","45":"tbounceb"}' '{"15":"theavyxx","45":"talwaysr"}' '{"15":"theavyxx","45":"taftersx","55":"tshortfu"}' '{"15":"theavyxx","45":"taftersx","55":"tpayback"}' | sh war_tal2.sh 60 protector versatility 1 $pk; done
echo "== protector 15 tier at 20"; printf '%s\n' '{}' '{"15":"theavyxx"}' '{"15":"triposte"}' '{"15":"twidexxx"}' | sh war_tal2.sh 20 protector versatility 1 1
echo "== area"; WARPK=1,2,3,4 WARP=$P python3 war_area.py 10 6; WARPK=1,2,3,4 WARP=$P python3 war_area.py 30 6; WARPK=2,3,4,5 WARP=$P python3 war_area.py 60 6
echo "== pack lean"; python3 war_packlean.py $P
echo "== protector taken"; WARP=$P python3 war_ptaken.py 60 4 8; WARP=$P python3 war_ptaken.py 60 1 8
echo "== gear at 60"; python3 gen.py "$(cat $P)" >/dev/null; echo destroyer; sh war_gear2.sh destroyer 0 '{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}'; echo protector; sh war_gear2.sh protector 1 '{"15":"theavyxx","45":"taftersx"}'
echo "== group, 40 ft start, tank fix, wait 1.5 then 3"; for w in 1.5 3; do WAR_TANKFOCUS=1 WTDIST=40 WAIT=$w WARP=$P python3 war_tank.py 60 $O 100; done
echo "== group on one mob"; WAR_TANKFOCUS=1 WTDIST=40 WTLAST=1 WAIT=1.5 WARP=$P python3 war_tank.py 60 $O 100 1
echo "== loophole"; python3 war_lh.py $P
echo "== done"
