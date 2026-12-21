run () {
	python3 gen_mage.py "$(python3 -c "import json,sys;d=json.load(open(__import__('os').environ.get('PF','mag_p5.json')));d.update(json.loads(sys.argv[1]));print(json.dumps(d))" "$1")" && TALENTS=$2 FOCUS=${F:-versatility} CLASS=mage SPEC=elemental ./pr mag ${L:-40} 1 360 16 uncommon 30 0 brief full,lean,trim | awk -v t="$1 $2" '/%/{printf "%s %s %s | ",$1,$2,$3} END{print t}'
}
