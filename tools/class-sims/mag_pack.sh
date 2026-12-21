# mag_pack.sh LEVEL PACK PARAMS-OVERRIDE TALENTS
python3 gen_mage.py "$(python3 -c "import json,sys;d=json.load(open('mag_p4.json'));d.update(json.loads(sys.argv[1]));print(json.dumps(d))" "$3")" && TALENTS=$4 FOCUS=versatility CLASS=mage SPEC=elemental ./pr mag $1 $2 ${SECS:-60} 16 uncommon 30 0 brief pack,full | awk -v t="$2 $4" '/%/{printf "%s %s | ",$1,$2} END{print t}'
