#!/bin/sh
# war_bchk.sh PARAMS: Protector threat in plain quest gear, and crit against mastery, at 30 and 60.
export WAR_THREADS=2
python3 gen.py "$(cat $1)" >/dev/null || exit 1
for l in 30 60; do
  TP=$(python3 -c "import json;print(json.dumps({k:v for k,v in {'15':'theavyxx','45':'taftersx'}.items() if int(k)<=$l}))")
  printf "protector $l:"; for f in "" crit mastery; do printf " %s %s" "${f:-plain}" "$(TALENTS="$TP" SPEC=protector FOCUS=$f nice ./war_pr . $l 1 360 16 uncommon 5 1 brief full | awk '/%/{print $2"/"$NF}')"; done; echo
done
