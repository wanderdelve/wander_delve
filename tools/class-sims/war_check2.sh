#!/bin/sh
# war_check2.sh: quest pace, packs and talent tiers on war_final.json with ./war_pr.
B='{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"}'
python3 -c "import json; d=json.load(open('war_final.json')); d['extra']='war_extra2.json'; print(json.dumps(d))" > war_chk.json
python3 gen.py "$(cat war_chk.json)" || exit 1
echo "== destroyer quest pace (worn gear, fights back), ratio to target"
for x in '10 12.3 1.10 {}' '20 14.9 1.20 {"15":"theavyxx"}' '30 15.1 1.25 {"15":"theavyxx","25":"tangryxx"}' '40 15.3 1.30 {"15":"theavyxx","25":"tangryxx"}' '50 15.5 1.35 {"15":"theavyxx","25":"tangryxx","45":"texposed"}' '60 15.6 1.40 '"$B"; do
 set -- $x; TALENTS="$4" FOCUS=crit ./war_pr . $1 1 $2 200 worn 5 1 brief solo | awk -v l=$1 -v m=$3 '/%/{d=$2} /base/{printf "  %s: %.2f\n",l,d/$NF/m}'; done
echo "== protector quest pace, ratio to base line"
for x in '10 13.5 {}' '20 17.9 {"15":"theavyxx"}' '30 18.9 {"15":"theavyxx"}' '40 19.9 {"15":"theavyxx"}' '50 20.9 {"15":"theavyxx","45":"taftersx"}' '60 21.9 {"15":"theavyxx","45":"taftersx"}'; do
 set -- $x; TALENTS="$3" SPEC=protector FOCUS=versatility ./war_pr . $1 1 $2 200 worn 5 1 brief solo | awk -v l=$1 '/%/{d=$2} /base/{printf "  %s: %.2f\n",l,d/$NF}'; done
echo "== destroyer packs at 60, crit gear, Wide Arc (share of best single-target build on one)"
st=$(TALENTS="$B" FOCUS=crit ./war_pr . 60 1 360 8 uncommon 5 0 brief full | awk '/%/{print $2}')
for p in 3 5; do TALENTS='{"15":"twidexxx","25":"tangryxx","45":"texposed","55":"topenwxx"}' FOCUS=crit ./war_pr . 60 $p 360 6 uncommon 5 0 brief full,cleave,area | awk -v p=$p -v st=$st '/%/{printf "  %s on %s: %.2f\n",$1,p,$2/st}'; done
echo "== destroyer talents at 60 crit (full)"
while read -r t; do printf '  %-70s ' "$t"; TALENTS="$t" FOCUS=crit ./war_pr . 60 1 360 12 uncommon 5 0 brief full | awk '/%/{print $2}'; done <<X
$B
{"15":"tquickxx","25":"tangryxx","45":"texposed","55":"topenwxx"}
{"15":"twidexxx","25":"tangryxx","45":"texposed","55":"topenwxx"}
{"15":"theavyxx","25":"tfightxx","45":"texposed","55":"topenwxx"}
{"15":"theavyxx","25":"tangryxx","45":"tsetupxx","55":"topenwxx"}
{"15":"theavyxx","25":"tangryxx","45":"trollxxx","55":"topenwxx"}
{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"trestlxx"}
{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"tendless"}
X
echo "== destroyer 15 tier at 20, 45 tier at 50"
for t in '{}' '{"15":"theavyxx"}' '{"15":"tquickxx"}'; do printf '  20 %-40s ' "$t"; TALENTS="$t" FOCUS=crit ./war_pr . 20 1 360 12 uncommon 5 0 brief full | awk '/%/{print $2}'; done
for t in '{"15":"theavyxx","25":"tangryxx"}' '{"15":"theavyxx","25":"tangryxx","45":"texposed"}' '{"15":"theavyxx","25":"tangryxx","45":"tsetupxx"}'; do printf '  50 %-60s ' "$t"; TALENTS="$t" FOCUS=crit ./war_pr . 50 1 360 12 uncommon 5 0 brief full | awk '/%/{print $2}'; done
echo "== protector talents at 60 versatility (full threat, taken)"
while read -r t; do printf '  %-40s ' "$t"; TALENTS="$t" SPEC=protector FOCUS=versatility ./war_pr . 60 1 360 12 uncommon 5 1 brief full | awk '/%/{print $2, $NF}'; done <<X
{}
{"15":"theavyxx"}
{"15":"triposte"}
{"45":"tbounceb"}
{"45":"taftersx"}
{"55":"tshortfu"}
X
