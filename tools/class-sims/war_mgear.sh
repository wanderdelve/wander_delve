#!/bin/sh
# war_mgear.sh PARAMS [LEVELS] [SPECS]: gear focus values for the Might mastery, and full against lean in mastery gear.
export WAR_THREADS=2
python3 gen.py "$(cat $1)" >/dev/null || exit 1
for l in ${2:-30 60}; do
  TD=$(python3 -c "import json;print(json.dumps({k:v for k,v in {'15':'theavyxx','25':'tangryxx','45':'texposed','55':'topenwxx'}.items() if int(k)<=$l}))")
  TP=$(python3 -c "import json;print(json.dumps({k:v for k,v in {'15':'theavyxx','45':'taftersx'}.items() if int(k)<=$l}))")
  case "${3:-d p}" in *d*)
  printf "destroyer $l:"; for f in crit haste mastery versatility; do printf " %s %s" $f "$(TALENTS="$TD" SPEC=destroyer FOCUS=$f nice ./war_pr . $l 1 360 16 uncommon 5 0 brief full | awk '/%/{print $2}')"; done; echo
  TALENTS="$TD" SPEC=destroyer FOCUS=mastery nice ./war_pr . $l 1 360 16 uncommon 5 0 full full,lean | rg -v base | sed 's/^/   /' | cut -c1-230;; esac
  case "${3:-d p}" in *p*)
  printf "protector $l (threat/taken):"; for f in crit haste mastery versatility; do printf " %s %s" $f "$(TALENTS="$TP" SPEC=protector FOCUS=$f nice ./war_pr . $l 1 360 16 uncommon 5 1 brief full | awk '/%/{print $2"/"$NF}')"; done; echo;; esac
done
