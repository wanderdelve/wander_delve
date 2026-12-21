#!/bin/sh
python3 war_scale.py war_i.json destroyer
WARP=war_i.json sh war_pace.sh | sed -n 1,8p
