#!/bin/sh
# war_pall.sh PARAMS: Protector prefixes at every level, in a fixed guessed order.
P=$1
for x in "10 sslamwar,hobblwar,jabxxwar,chargwar" "20 sslamwar,hobblwar,jabxxwar,blockwar,wcryxwar,chargwar" "30 sslamwar,hobblwar,jabxxwar,gpounwar,blockwar,wcryxwar,chargwar,diginwar,disarwar" "40 sslamwar,hobblwar,jabxxwar,gpounwar,blockwar,wcryxwar,chargwar,diginwar,disarwar" "50 sslamwar,hobblwar,jabxxwar,gpounwar,blockwar,hitbkwar,wcryxwar,chargwar,diginwar,disarwar" "60 sslamwar,hobblwar,jabxxwar,gpounwar,blockwar,hitbkwar,wcryxwar,chargwar,diginwar,disarwar"; do set -- $x; WARP=$P python3 war_prefix.py protector $1 $2 8; done
