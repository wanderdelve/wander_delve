#!/bin/sh
# bal.sh PARAMS LEVELS KINDS [runs]: the engine's balance tool on the draft Warrior.
python3 gen.py "$(cat $1)" || exit 1
cp main/rot/rotations/warrior.json rd/stock-system/rotations/
DELVE_PACKAGES=$PWD/pk ../../target/release/wanderdelve-balance --world pk/fixture-world --levels $2 --gear uncommon --kinds $3 --runs ${4:-20} --tanks stock-system:warrior/protector --dealers stock-system:warrior/destroyer --healers "" --rotations-dir rd --rotation full --last out/bal-$$.json 2>&1 | awk '/threat|tank/{for(i=1;i<=NF;i++) if($i=="lead"||$i=="narrowest"||$i=="opening"||$i=="others"||$i=="worst"||$i=="up,") printf "%s %s ", $i, $(i+1); print "| "$0 ~ /^OFF/ ? "OFF" : "ok"; }' 
