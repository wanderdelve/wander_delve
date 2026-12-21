#!/usr/bin/env python3
"""Builds the draft stock-system Warrior record from gen.py's output (war_final.json numbers).

Reads main/stock-system/records/classes/warrior.json, adds what the sim left out, dresses every
ability, and writes ../packages/stock-system/records/classes/warrior.json.
"""
import copy, json, os

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = f"{HERE}/main/stock-system/records/classes/warrior.json"
OUT = f"{HERE}/../packages/stock-system/records/classes/warrior.json"

d = json.load(open(SRC))
A = {a["id"]: a for a in d["abilities"]}
S = {s["id"]: s for s in d["statuses"]}

# ---- colours ----
STEEL = ["#c8d2e0", "#ffffff"]
GOLD = ["#e0c070", "#fff2c8"]
EMBER = ["#d0482c", "#ffb070"]   # Destroyer
BLUE = ["#6a88b0", "#dce8f4"]    # Protector
DUST = ["#6a6460", "#d8d0c8"]
BLOOD = ["#8a1c1c", "#d05050"]
WARM = ["#e0a050", "#fff0c8"]
RED = ["#a04030", "#f0b090"]     # the class's own

# ---- visual layers ----
def ribbon(c=STEEL, length=0.18): return {"effect": "ribbon", "when": "cast", "colors": c, "on": "caster", "length": length, "opacity": 0.55}
def slash(c=STEEL, scale=0.8): return {"effect": "slash", "when": "impact", "colors": c, "scale": scale, "duration": 0.25, "opacity": 0.6}
def sparks(c=GOLD, count=10, scale=0.5, on=None):
    v = {"effect": "sparks", "when": "impact", "colors": c, "count": count, "scale": scale}
    if on: v["on"] = on
    return v
def jolt(c=STEEL, scale=0.5): return {"effect": "bolt", "when": "impact", "colors": c, "scale": scale, "duration": 0.2, "opacity": 0.6}
def wave(c=DUST, size=6, on="caster", when="impact"): return {"effect": "shockwave", "when": when, "colors": c, "on": on, "sizeEnd": size, "lifetime": 0.35, "opacity": 0.4, "facing": "ground"}
def daze(c=GOLD): return {"effect": "shockwave", "when": "impact", "colors": c, "at": "chest", "facing": "camera", "sizeEnd": 5, "lifetime": 0.3, "opacity": 0.5}
def ring(c=GOLD, scale=1.0, on=None, when="impact", dur=0.6):
    v = {"effect": "ring", "when": when, "colors": c, "scale": scale, "duration": dur, "opacity": 0.45}
    if on: v["on"] = on
    return v
def motes(c=GOLD, on="caster", when="cast"): return {"effect": "motes", "when": when, "colors": c, "on": on, "duration": 0.6, "rate": 18, "radius": 1.1, "gravity": -2, "lifetime": 0.9, "opacity": 0.6}
def shield(c=BLUE, on=None, when="impact", scale=0.6):
    v = {"effect": "shield", "when": when, "colors": c, "scale": scale, "duration": 0.4, "opacity": 0.5}
    if on: v["on"] = on
    return v
def glow(c=GOLD, on="caster", when="impact", dur=0.6): return {"effect": "glow", "when": when, "colors": c, "on": on, "scale": 0.8, "duration": dur, "opacity": 0.5}
def smoke(c=DUST, on="caster", when="cast"): return {"effect": "smoke", "when": when, "colors": c, "on": on, "count": 6, "scale": 0.4, "opacity": 0.3}
def shards(c=DUST, on="caster", count=12): return {"effect": "shards", "when": "impact", "colors": c, "on": on, "count": count, "scale": 0.5}
def flare(c=EMBER, on=None, scale=0.5):
    v = {"effect": "flare", "when": "impact", "colors": c, "scale": scale, "opacity": 0.5}
    if on: v["on"] = on
    return v
def swirl(c=BLOOD): return {"effect": "swirl", "when": "cast", "colors": c, "on": "caster", "scale": 0.8, "duration": 0.7, "opacity": 0.5}
def burst(c=GOLD): return {"effect": "burst", "when": "impact", "colors": c, "on": "caster", "scale": 0.5, "opacity": 0.5}

def snd(donor, impact=True, release=True, windup=False, loop=None):
    out = []
    if windup: out.append({"sound": f"stock-sounds:{windup}", "when": "cast", "volume": 0.05, "pitchVariation": 0.03})
    if release: out.append({"sound": f"stock-sounds:{donor}-release", "when": "launch" if windup else "cast", "volume": 0.05, "pitchVariation": 0.03})
    if loop: out.append({"sound": f"stock-sounds:{loop}", "when": "channel", "loop": True, "volume": 0.03, "pitchVariation": 0.03})
    if impact: out.append({"sound": f"stock-sounds:{donor}-impact", "when": "impact", "volume": 0.06, "pitchVariation": 0.05})
    return out

# ---- statuses and abilities added beyond the sim ----
def status(id, name, effects, duration=None, kind="buff", icon="broadsword", desc="", **kw):
    s = {"id": id, "name": name, "kind": kind, "effects": effects, "icon": icon}
    if desc: s["description"] = desc
    if duration is not None: s["duration"] = duration
    s.update(kw)
    d["statuses"].append(s); S[id] = s
    return s

def ability(id, name, level, target, effects, **kw):
    a = {"id": id, "name": name, "level": level, "target": target, "effects": effects}
    a.update(kw)
    d["abilities"].append(a); A[id] = a
    return a

# Sim-only pieces go.
d["abilities"] = [a for a in d["abilities"] if a["id"] != "opnxwar"]
del A["opnxwar"]

SERR = float(os.environ.get("WAR_SERR", "0.44"))  # trim on the Serrated stand-in, to match the tuned pool
SOFT = {"softCap": 6}
SOFT_NOTE = "Area damage past 5 enemies shrinks by 6 over the count, not the square root the plan asks (format gap 2)."

# Shared
S["sparrywa"]["notes"] = "Level 8 passive: 5% more parry, a guess the sims carry but haven't tuned."
status("sknockwa", "Knocked Out", [{"type": "control", "control": "stun"}], 4, kind="debuff", icon="knockout", desc="Stunned.")
ability("knockwar", "Knockout", 12, "enemy", [
    {"type": "status", "affects": "target", "status": "sknockwa"},
    {"type": "status", "affects": "enemies", "around": "target", "radius": 10, "max": 1, "exceptTarget": True,
     "status": "sknockwa", "when": [{"status": "ttwobird", "on": "self"}]},
], range="melee", school="physical", cost=[{"resource": "rage", "amount": 10}], cooldown=30, tags=["control"])
ability("gutpuwar", "Gut Punch", 14, "enemy", [
    {"type": "interrupt", "affects": "target", "lockout": 4},
], range="melee", school="physical", cooldown=15, gcd=0, tags=["interrupt", "utility"])
status("scripwar", "Crippled", [
    {"type": "stat", "stat": "movementSpeed", "multiply": 0.3},
    {"type": "control", "control": "disarm"},
], 20, kind="debuff", icon="broken-bone", desc="Greatly slowed, and can't make physical attacks. Breaks on damage.",
   breaksOn=["damage"], limit=1)
ability("crippwar", "Cripple", 16, "enemy", [
    {"type": "status", "affects": "target", "status": "scripwar"},
], range="melee", school="physical", creatureTypes=["humanoid", "mechanical"], tags=["control"])
ability("freedwar", "Freedom", 36, "self", [
    {"type": "dispel", "affects": "self", "dispels": ["stun", "fear", "slow", "root"], "count": 4},
], cooldown=120, gcd=0, tags=["utility"],
   notes="Can't be used while stunned or feared yet: everything is blocked while you're helpless (format gap 3). It still ends slows and roots.")

# Destroyer
status("sgritwar", "Grit Teeth", [{"type": "stat", "stat": "damageTaken", "multiply": 0.7}], 8, icon="grit", desc="Taking 30% less damage.")
ability("gritwar", "Grit Teeth", 26, "self", [{"type": "status", "affects": "self", "status": "sgritwar"}],
        cooldown=90, gcd=0, tags=["defense"], notes="Not in the tuning sim: a defensive, so it doesn't change damage.")
status("swarpkwa", "Warpath reset", [{"type": "trigger", "on": "kill", "effect": {"type": "cooldown", "affects": "self", "abilities": ["warpawar"], "reset": True},
                                      "when": [{"status": "sdestrwa", "on": "self"}]}], kind="hidden",
       notes="Level 60 passive: kills reset Warpath. The sim's long fights have no kills, so it wasn't tuned.")

# Protector
S["shobblwa"].update(icon="boot-kick", description="Moving 50% slower.")
status("sbrothwa", "Shield Brother", [{"type": "stat", "stat": "armor", "multiply": 1.3}], 1800, icon="shield-echoes",
       desc="30% more armor.", limit=1, notes="One ally at a time. The 30% is a guess, not tuned.")
ability("brothwar", "Shield Brother", 18, "ally", [{"type": "status", "affects": "target", "status": "sbrothwa"}],
        range=40, requires=[{"targetIs": "other"}], tags=["utility"])
ability("challwar", "Challenge", 40, "self", [{"type": "taunt", "affects": "enemies", "radius": 30, "duration": 6}],
        cooldown=120, gcd=0, tags=["taunt"])
status("sfortrwa", "Fortress", [{"type": "stat", "stat": "damageTaken", "multiply": 0.5}], 6, icon="defensive-wall",
       desc="Taking 50% less damage.",
       notes="Each tick gives the full 6 s, so a hasted channel doesn't cut it short (format gap 12).")
ability("fortrwar", "Fortress", 60, "self", [
    {"type": "status", "affects": "allies", "radius": 60, "status": "sfortrwa"},
    {"type": "threat", "affects": "enemies", "radius": 60, "multiply": 1.05},
], channel={"duration": 6, "ticks": 6}, cooldown=300, tags=["defense"],
   notes="Threat as healing would make is a 5% rise in your threat on each enemy within 60 ft each second, since no effect adds threat outright. Not in the tuning sim. Whether damage breaks the channel is the engine's default, not checked.")

# Talent abilities: Leap and To Your Side replace Charge.
charge = A["chargwar"]
ability("leapxwar", "Leap", 35, "ground", [
    {"type": "move", "affects": "self", "kind": "leap", "to": "ground", "height": 10},
    {"type": "damage", "affects": "enemies", "around": "ground", "radius": 10, "amount": {"attackPower": 0.55}, **SOFT},
] + [e for e in charge["effects"] if e["type"] in ("resource",) or e.get("status") == "sopenwar"],
    range=75, minRange=10, school="physical", cooldown=15, replaces="chargwar", tags=["movement"],
    levelCurve=charge["levelCurve"], notes=SOFT_NOTE + " Rage as Charge's.")
ability("tysidwar", "To Your Side", 35, "any", [
    {"type": "move", "affects": "self", "kind": "charge", "to": "target"},
    {"type": "damage", "affects": "target", "amount": {"attackPower": 0.55}, "when": [{"targetIs": "enemy"}]},
    {"type": "status", "affects": "target", "status": "schstnwa", "when": [{"targetIs": "enemy"}]},
    {"type": "taunt", "affects": "enemies", "around": "target", "radius": 15, "duration": 3, "when": [{"targetIs": "ally"}]},
    {"type": "status", "affects": "self", "status": "sopenwar"},
], range=75, minRange=25, school="physical", cooldown=15, replaces="chargwar", tags=["movement"],
   levelCurve=charge["levelCurve"],
   notes="Taunts the enemies within 15 ft of the ally, since nothing can ask whom an enemy is attacking (format gap 9).")

# ---- talents that were empty in the sim ----
S["tfreshxx"]["effects"] = [{"type": "trigger", "on": "kill", "effect": {"type": "cooldown", "affects": "self", "abilities": ["swindwar"], "by": 8}}]
S["tendless"]["effects"] = [{"type": "trigger", "on": "kill", "effect": {"type": "extend", "affects": "self", "status": "sspreewa", "seconds": 2, "maxShare": 2}}]
S["tendless"]["notes"] = "Scaled down with Wrecking Spree's shorter burst: 2 s a kill, to twice its length, in place of the plan's 5 s to 30 s. Not tuned: the sim's long fights have no kills."
S["tangryxx"]["notes"] = "Its rage is in Second Wind's own status."
S["topenwxx"]["notes"] = "Its extra bleed is in Serrated Blades' own status."
S["ttwobird"]["notes"] = "Its second stun is in Knockout's own effects."
status("tdoublec", "Double Charge", [{"type": "modify", "abilities": ["chargwar", "leapxwar", "tysidwar"], "change": "charges", "add": 1}], kind="hidden")
status("srunstwa", "Running Start", [{"type": "modify", "abilities": ["wreckwar"], "change": "damage", "multiply": 1.2}], 10,
       icon="sprint", desc="Your next Wreck hits 20% harder.", consumedBy={"abilities": ["wreckwar"]})
status("trunstxx", "Running Start", [{"type": "trigger", "on": "cast", "abilities": ["chargwar", "leapxwar"],
                                       "effect": {"type": "status", "affects": "self", "status": "srunstwa"}}], kind="hidden",
       notes="A flat 20% on the next Wreck after any Charge, since nothing measures distance moved (format gap 10).")
S["tcalledx"]["effects"][0]["cooldown"] = 20
S["tcalledx"]["notes"] = "Fires on any Taunt, with its own 20 s cooldown, since nothing can ask whether the enemy was on someone else (format gap 9)."
# Low Sweep: slows everything in front, still hurts only the target (agreed 2026-12-18).
S["tlowswee"]["effects"] = [{"type": "modify", "abilities": ["hobblwar"], "change": "", "overrides": {"effects": [
    {"type": "damage", "affects": "target", "amount": {"attackPower": 0.4}},
    {"type": "status", "affects": "enemies", "radius": 15, "cone": 120, "status": "shobblwa"},
]}}]
S["talwaysr"]["effects"] = [{"type": "trigger", "on": "takeDamage", "hit": "melee", "cooldown": 10,
                              "when": [{"ready": "blockwar"}, {"resource": "rage", "above": 9}, {"wielding": "shield"}],
                              "effect": {"type": "castAbility", "affects": "self", "ability": "blockwar"}}]
S["talwaysr"]["notes"] = "Casts Block when a melee hit lands and Block is ready, with its own 10 s cooldown, since cast-by-trigger doesn't start Block's."
status("sreflxwa", "Reflex", [{"type": "stat", "stat": "damageTaken", "multiply": 0.6}], 5, icon="stone-block", desc="Taking 40% less damage.")
S["treflexx"]["effects"] = [{"type": "trigger", "on": "wouldFallBelow", "threshold": 20, "cooldown": 180,
                              "when": [{"ready": "diginwar"}],
                              "effect": {"type": "status", "affects": "self", "status": "sreflxwa"}}]
S["treflexx"]["notes"] = "A 5 s Dig In when a hit would take you below 20%, while Dig In is ready. It has its own 3 min cooldown and doesn't start Dig In's."
S["tpayback"]["effects"][0]["effect"].update(SOFT)
S["tpayback"]["notes"] = "Hits for a flat amount, not more for damage taken: not yet built. " + SOFT_NOTE

# Serrated Blades: no bleed pool in the engine yet (format gap 1).
S["sserrawa"]["effects"] = [
    {"type": "trigger", "on": "dealDamage", "hit": "melee",
     "effect": {"type": "damage", "affects": "target", "category": "bleed", "school": "physical", "amount": {"shareOfTrigger": round(0.4*SERR, 3)}}},
    {"type": "trigger", "on": "dealDamage", "hit": "melee", "when": [{"status": "topenwxx", "on": "self"}],
     "effect": {"type": "damage", "affects": "target", "category": "bleed", "school": "physical", "amount": {"shareOfTrigger": round(0.24*SERR, 3)}}},
]
S["sserrawa"]["notes"] = (f"Each melee hit bleeds {round(40*SERR,1)}% of its damage at once ({round(64*SERR,1)}% with Open Wounds), in place of the bleed pool, which the engine can't hold yet (format gap 1). "
    f"The plan's 40% and 64% are trimmed to {SERR:g} of themselves, since damage landing at once did 7% more in a 60 s fight at 60. Trimmed, it matches the tuned pool (1.59 of the base line). Put back to 40% when the pool is built.")
d["statuses"] = [s for s in d["statuses"] if s["id"] != "sbleedwa"]

# Area caps
for aid in ("whirlwar", "gpounwar"):
    for e in A[aid]["effects"]:
        if e["type"] == "damage" and e["affects"] == "enemies": e.update(SOFT)
    A[aid]["notes"] = SOFT_NOTE
S["saftersh"]["effects"][0].update(SOFT)
S["saftersh"]["notes"] = SOFT_NOTE + " Hits where its enemies are 3 s later, not the spot you stood."

# ---- passives ----
d["passives"] += [{"status": "swarpkwa", "level": 60}]
d["passives"].sort(key=lambda p: p["level"])

# ---- specializations ----
sp = {s["id"]: s for s in d["specializations"]}
sp["destroyer"]["abilities"] += ["gritwar"]
sp["destroyer"]["description"] = "Damage. Swings a two-handed weapon for big hits, with short bursts and bleeds."
sp["protector"]["abilities"] += ["brothwar", "challwar", "fortrwar"]
sp["protector"]["description"] = "The tank. Holds a shield, takes the hits, and keeps enemies on itself."

# ---- text, looks and sounds for each ability ----
# id: (description, icon, animation, visuals, sounds, feel)
LIGHT = {}
MID = {"lunge": 1.0}
HEAVY = {"lunge": 1.2, "pause": 0.08, "shake": 0.2}
HUGE = {"lunge": 1.3, "pause": 0.12, "shake": 0.3}
DRESS = {
    "slamxwar": ("A hard weapon hit. Costs 15 rage.", "axe-swing", "attack",
                 [ribbon(), slash(), sparks(GOLD, 6, 0.4)], snd("overcukn"), MID),
    "jabxxwar": ("A quick, free hit that builds 6 rage. 6 s cooldown.", "sword-wound", "stab",
                 [jolt(STEEL, 0.4)], snd("thrustkn"), {"clipSpeed": 1.3}),
    "chargwar": ("Rush to an enemy 25 to 75 ft away, hitting and stunning it for 0.5 s as you land. Builds rage, unless you attacked in the last 5 s. 15 s cooldown.",
                 "charging-bull", "none", [smoke(), wave(DUST, 7, "target"), daze(GOLD)], snd("vaultxkn", release=True, impact=False) + snd("onrushkn", release=False), MID),
    "cleavwar": ("Hits your target and up to two beside it, twice when it hits three. Costs 20 rage.", "sword-slice", "attack",
                 [ribbon(STEEL, 0.28), slash(STEEL, 1.3), sparks(GOLD, 10, 0.5)], snd("greatskn"), MID),
    "swindwar": ("Heals you for 25% of your health over 10 s. 60 s cooldown.", "heart-plus", "castSelf",
                 [motes(WARM), ring(WARM, 1.0, "caster")], snd("mendimnk"), LIGHT),
    "knockwar": ("Stuns an enemy for 4 s. Costs 10 rage. 30 s cooldown.", "knockout", "punch",
                 [daze(GOLD), sparks(GOLD, 8, 0.4)], snd("bowlovkn"), HEAVY),
    "gutpuwar": ("A blow to the gut that stops a cast and locks out its school for 4 s. 15 s cooldown.", "fist", "punch",
                 [sparks(STEEL, 6, 0.35), flare(GOLD, scale=0.3)], snd("pommelkn"), LIGHT),
    "crippwar": ("A humanoid or machine is greatly slowed and can't make physical attacks for 20 s. Damage breaks it. One at a time.", "broken-bone", "kick",
                 [slash(STEEL, 0.6), shards(DUST, "target", 8)], snd("hobblekn"), MID),
    "wcryxwar": ("You and allies within 90 ft get 50% haste for 15 s. 3 min cooldown.", "screaming", "shout",
                 [ring(RED, 2.2, "caster", "cast", 1.0), motes(RED)], snd("fervorkn"), LIGHT),
    "freedwar": ("Ends stuns, fears, roots and slows on you. 2 min cooldown.", "breaking-chain", "castSelf",
                 [burst(GOLD), ring(GOLD, 1.2, "caster")], snd("unshamnk"), LIGHT),
    "hitbkwar": ("For 10 s, you strike back at whatever hits you, at most twice a second. 90 s cooldown.", "return-arrow", "castSelf",
                 [shield(STEEL, "caster", "cast", 0.8), sparks(GOLD, 8, 0.4, "caster")], snd("turnthkn"), LIGHT),
    # Destroyer
    "wreckwar": ("The big hit. Builds 10 rage. 8 s cooldown.", "hammer-drop", "bigAttack",
                 [ribbon(EMBER, 0.25), slash(STEEL, 1.2), sparks(EMBER, 14, 0.6)], snd("breakikn"), HEAVY),
    "flankwar": ("A hit that leaves the enemy Outflanked for 15 s: allies have 5% more crit chance on it. 12 s cooldown.", "backstab", "stab",
                 [slash(STEEL, 0.9), sparks(GOLD, 10, 0.5)], snd("windowkn"), MID),
    "finiswar": ("A heavy hit, only on an enemy below 20% health. Costs 15 rage.", "decapitation", "bigAttack",
                 [ribbon(EMBER, 0.3), slash(STEEL, 1.3), flare(EMBER, scale=0.6)], snd("fallinkn"), HUGE),
    "spreewar": ("Your single-target strikes do 36% more damage for 5 s. 2 min cooldown.", "muscle-up", "shout",
                 [flare(EMBER, "caster", 0.8), motes(EMBER), ring(EMBER, 1.4, "caster", "cast")], snd("heavyhkn"), HEAVY),
    "gritwar": ("You take 30% less damage for 8 s. 90 s cooldown.", "grit", "castSelf",
                [glow(STEEL, "caster", "cast"), shards(STEEL, "caster", 8)], snd("gritxxkn"), LIGHT),
    "whirlwar": ("Hits everything within 12 ft, and again when it hits four or more. Costs 15 rage. 8 s cooldown.", "spinning-sword", "spinningAttack",
                 [ring(EMBER, 1.6, "caster", dur=0.35), shards(STEEL, "caster", 12), sparks(EMBER, 12, 0.5, "caster")], snd("roundckn"), HEAVY),
    "haymawar": ("A 2 s wind-up, then a huge hit. Costs 20 rage. 20 s cooldown.", "punch-blast", "bigAttack",
                 [glow(EMBER, "caster", "cast", "cast"), slash(STEEL, 1.5), wave(EMBER, 8, "target")],
                 snd("wrathckn", windup="supprekn-windup"), HUGE),
    "serrawar": ("For 15 s, each of your melee hits makes the enemy bleed. 2 min cooldown.", "serrated-slash", "castSelf",
                 [swirl(BLOOD), sparks(BLOOD, 10, 0.5, "caster")], snd("wakethkn"), LIGHT),
    "warpawar": ("Resets the cooldowns of Charge, Wreck and Whirling Slash. 60 s cooldown, which resets whenever you kill something.", "crossed-axes", "shout",
                 [wave(EMBER, 10, "caster"), flare(EMBER, "caster", 0.7)], snd("dauntikn"), HEAVY),
    "leapxwar": ("Jump to a spot 10 to 75 ft away, hitting everything within 10 ft where you land. Builds rage as Charge does. 15 s cooldown.", "jump-across", "none",
                 [smoke(), wave(DUST, 10, "ground"), shards(DUST, "ground", 12)], snd("vaultxkn", impact=False) + snd("fellinkn", release=False), HEAVY),
    # Protector
    "sslamwar": ("Slams your shield into an enemy, for high threat. Costs 15 rage. Needs a shield.", "shield-bash", "shieldBash",
                 [shield(BLUE), sparks(BLUE, 10, 0.5)], snd("shieldkn"), MID),
    "tauntwar": ("Makes an enemy up to 75 ft away attack you for 4 s. 8 s cooldown.", "beckon", "shout",
                 [flare(BLUE, scale=0.5)], snd("calloukn", impact=False), LIGHT),
    "hobblwar": ("A knee-cracking blow that slows the enemy by 50% for 10 s. 6 s cooldown.", "boot-kick", "kick",
                 [slash(STEEL, 0.6), smoke(DUST, "target", "impact")], snd("hobblekn"), MID),
    "brothwar": ("Gives one other party member 30% more armor for 30 min. One ally at a time.", "shield-echoes", "castOnAlly",
                 [shield(BLUE, "target", "impact", 0.9), glow(BLUE, "target")], snd("accolakn"), LIGHT),
    "blockwar": ("For 6 s you block 30% more often, and your first block in that time gives 5 rage. Costs 10 rage. 10 s cooldown. Needs a shield.", "round-shield", "castSelf",
                 [shield(BLUE, "caster", "cast", 0.9)], snd("holdthkn"), LIGHT),
    "diginwar": ("You take 40% less damage for 10 s. 3 min cooldown.", "stone-block", "castSelf",
                 [shield(BLUE, "caster", "cast", 1.1), wave(DUST, 6, "caster")], snd("grimrekn"), HEAVY),
    "disarwar": ("The enemy can't make melee attacks for 6 s. One that can't be disarmed does 20% less physical damage to you instead. 45 s cooldown.", "drop-weapon", "attack",
                 [sparks(STEEL, 10, 0.5), shards(STEEL, "target", 6)], snd("shovexkn"), MID),
    "gpounwar": ("Pounds the ground, hitting everything within 10 ft and slowing their swings by 5% for 12 s. 10 s cooldown.", "earth-crack", "groundSlam",
                 [wave(DUST, 12, "caster"), shards(DUST, "caster", 14), ring(BLUE, 1.4, "caster", dur=0.35)], snd("fellinkn"), {"lunge": 1.0, "pause": 0.08, "shake": 0.25}),
    "challwar": ("Every enemy within 30 ft must attack you for 6 s. 2 min cooldown.", "shouting", "shout",
                 [ring(BLUE, 2.5, "caster", "cast", 1.0), motes(BLUE)], snd("wholeakn"), HEAVY),
    "refuswar": ("30% more health for 12 s. 3 min cooldown.", "heart-wings", "castSelf",
                 [glow(RED, "caster", "cast"), ring(RED, 1.4, "caster")], snd("unbrokkn"), HEAVY),
    "fortrwar": ("Channeled for 6 s: you and all allies within 60 ft take 50% less damage, and you gain threat on enemies nearby. 5 min cooldown.", "defensive-wall", "castChannel",
                 [shield(BLUE, "caster", "channel", 1.4), ring(BLUE, 3.0, "caster", "cast", 1.0)],
                 snd("ramparkn", impact=False) + snd("bulwarkn", release=False), HUGE),
    "tysidwar": ("Rush to an enemy or ally 25 to 75 ft away. On an enemy, you hit and stun it. On an ally, enemies within 15 ft of it attack you for 3 s. 15 s cooldown.", "shield-reflect", "none",
                 [smoke(), ring(BLUE, 1.6, "target")], snd("standbkn"), MID),
}
for aid, (desc, icon, anim, vis, sounds, feel) in DRESS.items():
    a = A[aid]
    a["description"] = desc
    a["icon"] = icon
    a["animation"] = anim
    a["visuals"] = vis
    a["sounds"] = sounds
    for k, v in feel.items(): a[k] = v
missing = [a["id"] for a in d["abilities"] if a["id"] not in DRESS]
assert not missing, missing

# ---- status text and icons ----
SDESC = {
    "schstnwa": ("Stunned.", "charging-bull"),
    "soutfwar": ("5% more likely to take a crit.", "backstab"),
    "swcryxwa": ("50% haste.", "screaming"),
    "sspreewa": ("Single-target strikes do 36% more damage.", "muscle-up"),
    "sserrawa": ("Your melee hits make enemies bleed.", "serrated-slash"),
    "sblockwa": ("30% more likely to block. The first block gives 5 rage.", "round-shield"),
    "sdiginwa": ("Taking 40% less damage.", "stone-block"),
    "sdisstnd": ("Taking 20% less damage while your enemy is disarmed.", "drop-weapon"),
    "sdisarwa": ("Can't make melee attacks.", "drop-weapon"),
    "sgpounwa": ("Swinging 5% slower.", "earth-crack"),
    "shitbkwa": ("Striking back at whatever hits you.", "return-arrow"),
    "sopenwar": ("50% more threat.", "charging-bull"),
    "srefuswa": ("30% more health.", "heart-wings"),
    "ssecondw": ("Healing over time.", "heart-plus"),
    "sfreesla": ("Your next Shield Slam is free.", "shield-bash"),
    "ssetupwa": ("Your next Haymaker winds up faster and hits harder.", "punch-blast"),
    "saftersh": ("The ground will shake again.", "earth-crack"),
    "sexposed": ("Your next Finish works at any health.", "decapitation"),
    "smslamwa": ("Your next Slam hits harder.", "axe-swing"),
}
for sid, (desc, icon) in SDESC.items():
    S[sid]["description"] = desc
    S[sid]["icon"] = icon
for s in d["statuses"]:
    if s["kind"] == "hidden" and s.get("description") == s["name"]:
        del s["description"]
S["sdisarwa"]["notes"] = "Stands in for a real disarm, which mob swings skip: the mob does 20% less damage (format gap 5)."
S["sdisstnd"]["notes"] = "The Protector's own 20% less damage taken, the sim's stand-in for Disarm on an enemy that can't be disarmed (format gap 5)."
S["sblockwa"]["notes"] = "30% more block chance for 6 s, in place of blocking the next 3 hits (the plan's open item)."
S["sragexwa"]["notes"] = "Swing rage by specialization, 8 for Destroyer's two-handers and 7 for Protector's one-handers, since rage can't go by weapon speed (format gap 13)."
S["smastxwa"].pop("description", None)
S["smastxwa"]["notes"] = ("Each spec's part asks for its spec status. Protector's blocks stopping more is a heal of a mastery-grown share of each blocked hit, "
                          "since how much a block stops is fixed in the engine (30%) and no stat changes it. "
                          "Block's rage comes once a Block (a 6 s trigger cooldown, as long as Block lasts), and the mastery part tops out at 4.5, "
                          "so a Block gives back at most 9.5 of its 10 rage cost, in any gear.")
S["sdtak0wa"]["notes"] = S["sthre0wa"]["notes"] = "Protector's toughness and threat grow in steps at 10, 20 and on, from the tuning sim."

# ---- talents ----
TAL = {
    "theavyxx": ("Slam and Shield Slam cost 20 rage and hit harder: Slam 50%, Shield Slam 35%.", None),
    "tquickxx": ("Your crits reset Jab's cooldown.", "destroyer"),
    "twidexxx": ("A Cleaving Slash that hits three or more gives back 10 rage.", None),
    "triposte": ("Each parry resets Jab's cooldown.", "protector"),
    "tfightxx": ("Each Wreck makes Second Wind last 3 s longer.", "destroyer"),
    "tangryxx": ("Second Wind also gives 2 rage a second.", "destroyer"),
    "tfreshxx": ("Each kill takes 8 s off Second Wind's cooldown.", "destroyer"),
    "tlowswee": ("Hobble slows everything in front of you, and still hurts only its target.", "protector"),
    "tcalledx": ("Taunt makes your next Shield Slam free.", "protector"),
    "ttwobird": ("Knockout also stuns a second enemy within 10 ft.", "protector"),
    "texposed": ("Flanking Blow lets you use Finish once at any health.", "destroyer"),
    "tsetupxx": ("Each Wreck halves your next Haymaker's wind-up, so two make it instant, and makes it 20% harder.", "destroyer"),
    "trollxxx": ("Whirling Slash becomes a 3 s channel you can walk with, hitting each second for 60%.", "destroyer"),
    "tbounceb": ("Each hit you block takes 10 s off Disarm's cooldown.", "protector"),
    "talwaysr": ("Block goes off by itself when you're hit, if it's ready and you have the rage.", "protector"),
    "taftersx": ("Ground Pound hits again 3 s later, for 25%.", "protector"),
    "topenwxx": ("Your bleeds deal 60% more.", "destroyer"),
    "trestlxx": ("Each Flanking Blow takes 4 s off Wrecking Spree's cooldown.", "destroyer"),
    "tendless": ("Each kill makes Wrecking Spree last 2 s longer, up to twice as long.", "destroyer"),
    "tshortfu": ("Each Shield Slam takes 3 s off Dig In's cooldown.", "protector"),
    "treflexx": ("Dig In goes off by itself for 5 s if a hit would take you below 20% health while it's ready.", "protector"),
    "tpayback": ("When Refuse to Fall ends, it hits everything within 10 ft.", "protector"),
}
tiers = d["talents"]
for lv, ts in tiers.items():
    for t in ts:
        desc, spec = TAL[t["id"]]
        t["description"] = desc
        if spec:
            for g in t["grants"]: g["spec"] = spec
tiers["35"] = [
    {"id": "tdoublec", "name": "Double Charge", "description": "Charge can be used twice before it has to recover. Each use comes back in 15 s.",
     "grants": [{"status": "tdoublec"}]},
    {"id": "tleapxxx", "name": "Leap", "description": "Leap takes Charge's place: jump to a spot you pick, hitting everything where you land.",
     "grants": [{"ability": "leapxwar"}]},
    {"id": "trunstxx", "name": "Running Start", "description": "After a Charge, your next Wreck hits 20% harder.",
     "grants": [{"status": "trunstxx", "spec": "destroyer"}]},
    {"id": "ttysidex", "name": "To Your Side", "description": "To Your Side takes Charge's place: it can also go to an ally, and taunts the enemies near them.",
     "grants": [{"ability": "tysidwar", "spec": "protector"}]},
]
d["talents"] = {k: tiers[k] for k in sorted(tiers, key=int)}

# ---- the class ----
d["description"] = ("A fighter who builds rage by hitting and being hit, then spends it on heavy blows. "
                    "The Destroyer swings a two-handed weapon for damage. The Protector holds a shield and keeps enemies on itself.")
d["mastery"]["description"] = "Destroyer: Wreck, Finish and Haymaker give back rage and make your next Slam hit harder, both more with mastery. Protector: your blocks stop more of each hit, and the first block of each Block gives extra rage, both more with mastery."
d["colors"] = {"major": "#a04030", "minor": "#e0c070"}
d["tags"] = ["martial"]
d["notes"] = ("Draft Warrior, levels 1 to 60, from plans/classes-simple-four-warrior.md and the tuned numbers in "
              "design/tmp/simple-four/war_final.json. Stand-ins for what the format can't say yet carry their own notes; "
              "see plans/classes-simple-four-format-gaps.md. Charge's hit is tuned as if it lands at the start of every fight.")

# Order: by level, shared first.
d["abilities"].sort(key=lambda a: a["level"])
json.dump(d, open(OUT, "w"), indent=1, ensure_ascii=False)
print("wrote", OUT, len(d["abilities"]), "abilities", len(d["statuses"]), "statuses")
