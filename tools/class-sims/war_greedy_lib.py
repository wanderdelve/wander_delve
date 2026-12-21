import json
LV=dict(slamxwar=1,jabxxwar=1,chargwar=2,swindwar=6,wreckwar=10,flankwar=10,finiswar=20,wcryxwar=20,spreewar=24,haymawar=40,serrawar=50,warpawar=60,
        sslamwar=10,hobblwar=10,blockwar=20,diginwar=24,disarwar=26,gpounwar=30,hitbkwar=46)
CX=dict(wcryxwar=2,swindwar=2,serrawar=2,spreewar=2,warpawar=2,finiswar=2,hitbkwar=2,diginwar=2)
FULL={"destroyer":["wcryxwar","angry","serrawar","spreewar","chargwar","warp","wreckwar","flankwar","haymawar","*","jabxxwar","slamxwar"],
      "protector":["wcryxwar","hitbkwar","chargwar","gpounwar","diginwar","blockwar","disarwar","hobblwar","sslamwar","jabxxwar"]}
TOK={"angry":"swindwar","warp":"warpawar","*":"finiswar"}
TAL={"destroyer":{"15":"theavyxx","25":"tangryxx","45":"texposed","55":"topenwxx"},"protector":{"15":"theavyxx","45":"taftersx"}}
def tal_for(spec,level): return {k:v for k,v in TAL[spec].items() if int(k)<=level}
def setup(spec):
    import os
    full=json.loads(os.environ['WARFULL']) if os.environ.get('WARFULL') else FULL[spec]
    if spec=="destroyer": return full,TOK,"crit","0","extra"
    return full,{},"versatility","1","pextra"
