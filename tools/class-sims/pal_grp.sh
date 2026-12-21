#!/bin/zsh
export WAR_BACK=15
for l in 30 60; do for n in 3 4; do echo "== group L$l pack $n back 15"; FROM=${FROM:-3} python3 pal_tank.py ${P:-pal_final5.json} $l hstrkpal,swdefpal,rblowpal,rshldpal,unbrkpal,rushipal 40 $n; done; done
