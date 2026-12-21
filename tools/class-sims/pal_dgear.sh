#!/bin/zsh
D=${PALDIR:-pal}; python3 gen_pal.py "$(cat $1)" >/dev/null
for l in ${=2}; do for tier in uncommon epic+100; do for f in crit versatility mastery; do
  d=$(TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' FOCUS=$f SPEC=defender CLASS=paladin ./pr_pal2 $D $l 3 360 12 $tier 5 1 brief full | awk '/%/{print $2, $NF}')
  echo "L$l $tier $f avenger 0 defender $d"; done; done; done
