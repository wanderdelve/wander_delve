#!/bin/sh
# war_dall.sh PARAMS: Destroyer prefixes at every level, in a fixed guessed order.
P=$1
for x in "10 wreckwar,flankwar,jabxxwar,slamxwar,swindwar,chargwar" "20 wreckwar,flankwar,jabxxwar,slamxwar,finiswar,wcryxwar,chargwar,swindwar" "30 wreckwar,flankwar,jabxxwar,slamxwar,finiswar,spreewar,swindwar,wcryxwar,chargwar" "40 wreckwar,flankwar,haymawar,jabxxwar,slamxwar,finiswar,spreewar,swindwar,wcryxwar,chargwar" "50 wreckwar,flankwar,haymawar,jabxxwar,slamxwar,finiswar,serrawar,spreewar,swindwar,wcryxwar,chargwar" "60 wreckwar,flankwar,haymawar,jabxxwar,slamxwar,finiswar,serrawar,spreewar,swindwar,wcryxwar,warpawar,chargwar"; do set -- $x; WARP=$P python3 war_prefix.py destroyer $1 $2 8; done
