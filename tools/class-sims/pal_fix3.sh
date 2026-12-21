#!/bin/zsh
P=pal_f4.json
python3 gen_pal.py "$(cat $P)"
for l in 30 60; do
 echo "== tier 15 avenger L$l single"; python3 pal_tal.py avenger $l crit 1 0 12 full,lean '{"15":"tbedgepa"}' '{"15":"tdeepwpa"}' '{"15":"tsteadpa"}'
 echo "== tier 15 avenger L$l pack3"; python3 pal_tal.py avenger $l crit 3 0 12 pack '{"15":"tbedgepa"}' '{"15":"tdeepwpa"}' '{"15":"tsteadpa"}'
 echo "== tier 15 defender L$l"; python3 pal_tal.py defender $l crit 3 1 12 full,lean '{"15":"twidelpa"}' '{"15":"tdeepwpa"}' '{"15":"tsteadpa"}'
done
echo "== defender balance"; TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' python3 pal_dchk2.py $P
echo "== defender vs avenger threat"; python3 pal_thr2.py $P
for l in 30 60; do for n in 3 4; do echo "== group L$l pack $n"; FROM=5 python3 pal_tank.py $P $l hstrkpal,swdefpal,rblowpal,rshldpal,unbrkpal 40 $n; FROM=3 python3 pal_tank.py $P $l hstrkpal,swdefpal,rblowpal 40 $n; done; done
