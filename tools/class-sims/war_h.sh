#!/bin/sh
sh war_ptal.sh war_h.json 60
python3 war_scale.py war_h.json destroyer
python3 war_scale.py war_h.json protector
WARP=war_h.json sh war_pace.sh
