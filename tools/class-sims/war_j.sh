#!/bin/sh
python3 war_scale.py war_j.json destroyer
WARP=war_j.json sh war_pace.sh | sed -n 1,8p
