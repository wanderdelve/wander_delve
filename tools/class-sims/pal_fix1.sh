#!/bin/zsh
echo "== avenger balance"; TALENTS='{"15":"tbedgepa","45":"tlgsenpa","55":"tlgdaypa"}' python3 pal_atune2.py $1
echo "== defender balance"; TALENTS='{"15":"twidelpa","45":"tlguarpa","55":"tkeptvpa"}' python3 pal_dchk2.py $1
