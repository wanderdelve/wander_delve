#!/bin/sh
# war_mtest.sh PARAMS: rough pass on the new masteries at 30 and 60: gear focus values, and whether holding rage beats spending it.
export WAR_THREADS=2
F='["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"]'
python3 - "$1" "$F" <<'PY'
import json,sys
f=json.loads(sys.argv[2]); sw=lambda a,c:[[x,c] if x==a else x for x in f]
json.dump({"hold60":sw("slamxwar","rage > 60"),"hold80":sw("slamxwar","rage > 80"),"wreck40":sw("wreckwar","rage > 40")},open("war_m_rot.json","w"))
p=json.load(open(sys.argv[1])); p["extra"]="war_m_rot.json"; json.dump(p,open("war_m_p.json","w"))
PY
python3 gen.py "$(cat war_m_p.json)" >/dev/null
for l in 30 60; do
  TD=$(python3 -c "import json;print(json.dumps({k:v for k,v in {'15':'theavyxx','25':'tangryxx','45':'texposed','55':'topenwxx'}.items() if int(k)<=$l}))")
  TP=$(python3 -c "import json;print(json.dumps({k:v for k,v in {'15':'theavyxx','45':'taftersx'}.items() if int(k)<=$l}))")
  echo "== destroyer $l gear (full, one target)"
  for f in crit haste mastery versatility; do printf '  %-12s ' $f; TALENTS="$TD" SPEC=destroyer FOCUS=$f nice ./war_pr . $l 1 360 16 uncommon 5 0 brief full | awk '/%/{print $2}'; done
  echo "== destroyer $l rotations in mastery gear"
  TALENTS="$TD" SPEC=destroyer FOCUS=mastery nice ./war_pr . $l 1 360 16 uncommon 5 0 brief full,lean,trim,hold60,hold80,wreck40 | awk '/%/{print "  "$1, $2, $3}'
  echo "== protector $l gear (full, fights back): threat, taken"
  for f in crit haste mastery versatility; do printf '  %-12s ' $f; TALENTS="$TP" SPEC=protector FOCUS=$f nice ./war_pr . $l 1 360 16 uncommon 5 1 brief full | awk '/%/{print $2, $NF}'; done
  echo "== protector $l uses per minute, mastery gear"
  TALENTS="$TP" SPEC=protector FOCUS=mastery nice ./war_pr . $l 1 360 16 uncommon 5 1 full full | sed -n 2p
done
