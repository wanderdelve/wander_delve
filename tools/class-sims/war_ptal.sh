#!/bin/sh
# war_ptal.sh PARAMS LEVEL: Protector's 15 tier, threat and damage taken.
python3 -c "import json; d=json.load(open('$1')); print(json.dumps(d))" > war_ptal.json; python3 gen.py "$(cat war_ptal.json)" || exit 1
for t in '{"45":"taftersx"}' '{"15":"theavyxx","45":"taftersx"}' '{"15":"triposte","45":"taftersx"}'; do printf '  %s %-40s ' $2 "$t"; TALENTS="$t" SPEC=protector FOCUS=versatility ./war_pr . $2 1 360 12 uncommon 5 1 brief full | awk '/%/{print $2, $NF}'; done
