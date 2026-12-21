#!/bin/sh
# war_q.sh PARAMS: rescale both specs, then quest pace.
python3 war_scale.py $1 destroyer | tail -6; python3 war_scale.py $1 protector | tail -7; python3 war_qp.py $1
