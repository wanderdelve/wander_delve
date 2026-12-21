"""mag_record.py OUT.json: the Mage class record for the stock-system draft, from gen_mage.py's tuned Elemental and
Blood-damage parts (ele_final12.json, already generated to GEN) and blood_final9.json's healing numbers.
Heals are shares of a same-level tank's health, turned into spell power by K, read off the stock cleric's main heal."""
import json, sys, copy
import os
HERE = os.path.dirname(os.path.abspath(__file__))
GEN = os.environ.get("GEN", "/private/tmp/claude-503/s/168756395442/scratchpad/gen_mage.json")
OUT = sys.argv[1]
g = json.load(open(GEN))
B = json.load(open(f"{HERE}/blood_final9.json"))
E = json.load(open(f"{HERE}/ele_final12.json"))
GA = {a["id"]: a for a in g["abilities"]}
GS = {s["id"]: s for s in g["statuses"]}
GT = {t: {x["id"]: x for x in l} for t, l in g["talents"].items()}

# Spell power per share of a same-level tank's health, from the stock cleric's main heal (30% before 20, 40% after).
K = [[1, 4.1], [8, 4.1], [10, 3.41], [15, 3.2], [20, 2.96], [30, 2.83], [40, 2.7], [50, 2.75], [60, 3.03]]
# Measured on the shipped record (mag_hsize.py): what multiplies each point so Transfusion heals 40% of a same-level tank (30% before 20).
_CF = f"{HERE}/mag_healcal.json"
if os.path.exists(_CF):
    _C = json.load(open(_CF))
    K = [[l, round(k * _C.get(str(l), 1), 3)] for l, k in K]
KNOTE = "Heal sizes are shares of a same-level tank's health from the Blood model, turned into spell power by its level curve, which is read off the stock cleric's main heal. Not yet checked in a group sim."
EMUL = E["emul"]

# Colours
ARC = ["#8f7fff", "#e4e0ff"]; FIRE = ["#ff7a1a", "#ffd27a"]; ICE = ["#7fd8ff", "#eefaff"]
STORM = ["#9fb8ff", "#ffffff"]; EARTH = ["#8a6a3a", "#d8b878"]; BLOOD = ["#8a0f1e", "#e0485a"]; BLOODHI = ["#e0485a", "#ffb0b8"]


def snd(name, when, vol=0.05, pv=0.04, **k):
    return {"sound": "stock-sounds:" + name, "when": when, "volume": vol, "pitchVariation": pv, **k}


def V(effect, when, colors, scale=0.6, **k):
    return {"effect": effect, "when": when, "colors": colors, "scale": scale, **k}


def bolt_look(c, cast="glow", fly="motes", hit="burst", s=0.6):
    return [V(cast, "cast", c, s * 0.8, opacity=0.5), V(fly, "flight", c, s), V(hit, "impact", c, s, opacity=0.6)]


def dress(a, icon, anim, visuals, sounds, desc, iconColors=None, **k):
    a.update(description=desc, icon=icon, animation=anim, visuals=visuals, sounds=sounds, **k)
    if iconColors:
        a["iconColors"] = iconColors
    return a


def heal(share, **k):
    return {"type": "heal", "affects": "target", "amount": {"spellPower": round(share, 4)}, **k}


M = lambda n: [{"resource": "mana", "percent": n}]
A = {}


def add(a):
    A[a["id"]] = a
    return a


# ---------------------------------------------------------------- shared, levels 1 to 9 and on
bolt = copy.deepcopy(GA["bboltmag"]); snap = copy.deepcopy(GA["bsnapmag"])
add(dress(bolt, "crystal-ball", "cast", bolt_look(ARC),
          [snd("arcane", "cast", 0.035), snd("dreambcl-release", "launch"), snd("dreambcl-impact", "impact", 0.06)],
          "A bolt of plain magic. The filler before a specialization, and Blood's when it fights alone.",
          speed=60, notes="Its curve is Blood's fighting curve from 10; before 10 it holds the level-10 size, not tuned yet. Elemental replaces it with Fireball."))
add(dress(snap, "magic-swirl", "castSelf", [V("sparks", "cast", ARC, 0.4), V("burst", "impact", ARC, 0.5, opacity=0.6)],
          [snd("shimmer", "cast", 0.04), snd("arcane", "impact", 0.06)],
          "An instant hit of plain magic on a short cooldown.", notes="Elemental replaces it with Flame Blast."))
snap["animation"] = "cast"
add(dress({"id": "slowmage", "name": "Slow", "level": 2, "target": "enemy", "range": 90, "school": "arcane",
           "effects": [{"type": "status", "affects": "target", "status": "sslowmag"}], "tags": ["spell", "utility"], "cost": M(3)},
          "snail", "cast", [V("swirl", "cast", ARC, 0.4, opacity=0.5), V("ring", "impact", ARC, 0.7, on="target", opacity=0.5)],
          [snd("arcane", "cast", 0.035), snd("heavylcl-impact", "impact")],
          "One enemy moves at half speed for 10 s.", notes="Elemental replaces it with Frost Blast, Blood with Blood Spray."))
add(dress({"id": "bolstmag", "name": "Bolster", "level": 4, "target": "ally", "range": 120, "school": "arcane",
           "effects": [heal(0.20)], "tags": ["spell", "heal", "defensive"], "castTime": 2.5, "cost": M(6), "levelCurve": K},
          "healing", "castOnAlly", [V("glow", "cast", ARC, 0.4, opacity=0.5), V("motes", "impact", ["#b8f0c0", "#f4f2ff"], 0.7, direction="up", gravity=-1.5, count=10)],
          [snd("soothecl-windup", "cast", 0.035), snd("heal", "impact", 0.05)],
          "A small heal with a cast time, on you or an ally.", iconColors=["#58c060"],
          notes="About a fifth of a same-level tank's health. " + KNOTE + " Blood replaces it with Transfusion."))
add(dress({"id": "mendcmag", "name": "Mender's Charm", "level": 4, "target": "none", "school": "arcane",
           "effects": [{"type": "status", "affects": "allies", "radius": 120, "status": "smendcmg"}], "tags": ["spell", "utility"],
           "cost": M(4), "requires": [{"inCombat": False}]},
          "linked-rings", "castOverhead", [V("ring", "impact", ARC, 1.2, on="caster", opacity=0.4), V("motes", "impact", ARC, 1.0, on="caster", direction="up", count=14)],
          [snd("charm000-windup", "cast", 0.035), snd("charm000-impact", "impact")],
          "Charms your party for an hour: each of them gets 5% more healing.",
          notes="The name isn't decided. Not a button in a fight, so it can only be cast out of combat."))
add(dress({"id": "newtmage", "name": "Newt", "level": 6, "target": "enemy", "range": 90, "school": "arcane",
           "effects": [{"type": "status", "affects": "target", "status": "snewtmag"}], "tags": ["spell", "utility"],
           "castTime": 1.5, "cost": M(5), "creatureTypes": ["humanoid", "beast", "dragonkin"]},
          "frog", "cast", [V("swirl", "cast", ARC, 0.5, opacity=0.5), V("smoke", "impact", ["#7fd07f", "#e4e0ff"], 0.8, on="target", count=12, opacity=0.5)],
          [snd("lullcl00-windup", "cast", 0.035), snd("lullcl00-impact", "impact")],
          "Turns a humanoid, beast or dragon into a newt for up to 30 s. Damage breaks it. One at a time.",
          notes="creatureTypes counts for nothing in the game yet. The newt itself is a control status: no newt body yet."))
add(dress({"id": "conjwmag", "name": "Conjure Water", "level": 6, "target": "self", "school": "arcane",
           "effects": [{"type": "heal", "affects": "self", "amount": {"maxHealth": 0.1}},
                       {"type": "resource", "affects": "self", "resource": "mana", "amount": {"shareOf": {"of": "maxResource", "resource": "mana", "share": 0.1}}}],
           "tags": ["spell", "utility"], "channel": {"duration": 10, "ticks": 10}, "castWhileMoving": False, "requires": [{"inCombat": False}]},
          "water-drop", "castChannel", [V("motes", "channel", ICE, 0.8, on="caster", rate=6, duration="cast", direction="up", gravity=-0.4)],
          [snd("tide0000-channelLoop", "channel", 0.03, loop=True)],
          "Out of combat, conjure water and drink it: over 10 s you get back all your health and mana. Moving stops it.",
          notes="Stand-in: no effect makes an item yet (format gaps 8), so it's a channel that restores health and mana. Damage breaking it isn't expressible as written; moving does."))
add(dress({"id": "wardmage", "name": "Ward", "level": 8, "target": "self", "school": "arcane",
           "effects": [{"type": "status", "affects": "self", "status": "swardmag"}], "tags": ["spell", "defensive"],
           "cooldown": 20, "gcd": 0, "cost": M(5)},
          "magic-shield", "castSelf", [V("shield", "impact", ARC, 0.7, on="caster", opacity=0.35), V("sparks", "impact", ARC, 0.5, on="caster")],
          [snd("dreamwcl-impact", "impact")],
          "A shield on you that soaks up damage worth a fifth of your health, for 30 s.",
          notes="Not tuned: a fifth of your health is a placeholder."))
add(dress({"id": "astepmag", "name": "Arcane Step", "level": 12, "target": "self", "school": "arcane",
           "effects": [{"type": "move", "affects": "self", "kind": "blink", "distance": 30},
                       {"type": "dispel", "affects": "self", "dispels": ["root"], "count": 3}],
           "tags": ["spell", "utility", "movement"], "cooldown": 20, "gcd": 0, "levelCurve": K},
          "teleport", "none", [V("flare", "cast", ARC, 0.6, on="caster", opacity=0.6), V("motes", "impact", ARC, 0.7, on="caster", count=12)],
          [snd("sleepwcl-release", "cast"), snd("sleepwcl-impact", "impact")],
          "A short hop forward, 30 ft. Works while you're rooted, and frees you.",
          notes="Its level curve is the heal curve, for the Pulse Step Between puts down."))
add(dress({"id": "cutshmag", "name": "Cut Short", "level": 14, "target": "enemy", "range": 90, "school": "arcane",
           "effects": [{"type": "interrupt", "affects": "target", "lockout": 4}], "tags": ["spell", "utility"], "cooldown": 24, "gcd": 0},
          "interdiction", "cast", [V("bolt", "flight", ARC, 0.5), V("ring", "impact", ARC, 0.5, on="target", opacity=0.6)],
          [snd("quellcl0-impact", "impact")],
          "Interrupts a cast, and locks that school out for 4 s.", notes="Elemental replaces it with Shocking Blast."))
add(dress({"id": "unweamag", "name": "Unweave", "level": 16, "target": "ally", "range": 120, "school": "arcane",
           "effects": [{"type": "dispel", "affects": "target", "dispels": ["magic"]}], "tags": ["spell", "utility"], "cooldown": 8, "cost": M(4)},
          "cancel", "castOnAlly", [V("glow", "cast", ARC, 0.4, opacity=0.5), V("shards", "impact", ARC, 0.6, on="target")],
          [snd("unweavkn-release", "cast", 0.04), snd("unweavkn-impact", "impact")],
          "Takes a magic effect off an ally.", notes="The name isn't decided."))
add(dress({"id": "silenmag", "name": "Silence", "level": 18, "target": "ground", "range": 90, "school": "arcane",
           "effects": [{"type": "effectArea", "affects": "enemies", "around": "ground", "radius": 20, "lasts": 20, "every": 1,
                        "effect": {"type": "status", "affects": "self", "status": "ssilenmg"}},
                       {"type": "effectArea", "affects": "allies", "around": "ground", "radius": 20, "lasts": 20, "every": 1,
                        "effect": {"type": "status", "affects": "self", "status": "ssilenmg"}}],
           "tags": ["spell", "utility"], "cooldown": 90, "cost": M(8)},
          "silenced", "castGround", [V("decal", "impact", ARC, 1.0, on="ground", radius=20, spin=0.03, opacity=0.4),
                                     V("motes", "impact", ARC, 1.4, on="ground", radius=18, count=20, opacity=0.4)],
          [snd("shimmer", "cast", 0.035), snd("insomncl-impact", "impact")],
          "A zone 20 ft across where nobody can cast, friend or foe, for 20 s.",
          notes="Two areas, one for enemies and one for allies, since an area touches one side (format gaps). Not tuned."))
bm = copy.deepcopy(GA["bmomentm"])
bm["effects"] = [{"type": "status", "affects": "allies", "radius": 120, "status": "sbrightm"}]
bm["target"] = "none"
add(dress(bm, "sun-radiations", "castOverhead", [V("flare", "impact", ["#ffe08a", "#ffffff"], 1.2, on="caster", opacity=0.6),
                                                  V("ring", "impact", ["#ffe08a", "#ffffff"], 1.5, on="caster", opacity=0.4)],
          [snd("holy", "impact", 0.06)],
          "For 10 s, you and your party have 20% more chance to crit.", iconColors=["#e8c040"],
          notes="The name isn't decided. 3 min cooldown, so quest play holds it."))
add(dress({"id": "elsewmag", "name": "Elsewhere", "level": 26, "target": "self", "school": "arcane",
           "effects": [{"type": "status", "affects": "self", "status": "selsewmg"}], "tags": ["spell", "defensive"], "cooldown": 240, "gcd": 0},
          "invisible", "castSelf", [V("glow", "impact", ARC, 1.0, on="caster", opacity=0.4), V("motes", "impact", ARC, 0.8, on="caster", direction="up", count=16)],
          [snd("cocooncl-impact", "impact")],
          "For 6 s nothing can hurt you, and you can't act.",
          notes="Stand-in: you take no damage and are stunned for its time. Not tuned."))
add(dress({"id": "decoymag", "name": "Decoy", "level": 40, "target": "self", "school": "arcane",
           "effects": [{"type": "summon", "affects": "self", "unit": "udecoymg", "lasts": 6, "max": 1}],
           "tags": ["spell", "defensive"], "cooldown": 60, "gcd": 0},
          "shadow-follower", "castSelf", [V("flare", "impact", ARC, 0.8, on="caster", opacity=0.5), V("smoke", "impact", ARC, 0.8, on="caster", count=10, opacity=0.4)],
          [snd("whoosh", "impact", 0.05)],
          "Leaves an image of you that enemies nearby attack for 6 s.",
          notes="Stand-in: a summon that taunts around it (format gaps). Its look is a placeholder: there's no copy-the-caster look."))
draw = copy.deepcopy(GA["drawinmg"])
add(dress(draw, "meditation", "castChannel", [V("motes", "channel", ARC, 0.9, on="caster", rate=8, duration="cast", direction="up", gravity=-0.5),
                                               V("swirl", "channel", ARC, 0.8, on="caster", duration="cast", opacity=0.4)],
          [snd("trancecl-channelLoop", "channel", 0.03, loop=True)],
          "Channel for 3 s to draw back half your mana."))

# ---------------------------------------------------------------- Elemental
fb = copy.deepcopy(GA["fireball"]); fb["replaces"] = "bboltmag"
add(dress(fb, "fireball", "cast", [V("glow", "cast", FIRE, 0.6, opacity=0.6), V("embers", "flight", FIRE, 0.8), V("burst", "impact", FIRE, 0.9, opacity=0.7)],
          [snd("embermnk-release", "cast", 0.035), snd("fire", "launch"), snd("explosion", "impact", 0.06)],
          "A slow-cast ball of fire, much harder on a burning enemy.", iconColors=["#e05828"], speed=50))
fj = copy.deepcopy(GA["fjoltmag"]); fj["name"] = "Flame Blast"; fj["replaces"] = "bsnapmag"
add(dress(fj, "fire-ray", "cast", [V("sparks", "cast", FIRE, 0.4), V("flare", "impact", FIRE, 0.6, on="target", opacity=0.6), V("embers", "impact", FIRE, 0.5, on="target")],
          [snd("fire", "cast", 0.04), snd("embermnk-impact", "impact")],
          "An instant blast of fire that leaves the enemy burning for 18 s. Shares a short cooldown with the other blasts.", iconColors=["#e05828"]))
isp = copy.deepcopy(GA["ispearmg"])
add(dress(isp, "ice-spear", "cast", [V("glow", "cast", ICE, 0.4, opacity=0.5), V("beam", "impact", ICE, 0.4, opacity=0.6), V("shards", "impact", ICE, 0.6)],
          [snd("frost", "cast", 0.035), snd("frostmnk-release", "launch"), snd("frostmnk-impact", "impact")],
          "A quick spear of ice. Crits for certain after Frost Blast.", iconColors=["#58b8e8"],
          notes="It lands at once, with no flight: a travel time lets a second spear go before the first uses up Ice Ready, which cost 8% in long fights."))
fk = copy.deepcopy(GA["forkmage"])
add(dress(fk, "lightning-branches", "cast", [V("sparks", "cast", STORM, 0.5), V("bolt", "flight", STORM, 0.6, texture="lightning"), V("flare", "impact", STORM, 0.6, opacity=0.6)],
          [snd("forkedli-windup", "cast", 0.035), snd("forkedli-release", "launch"), snd("forkedli-impact", "impact")],
          "Lightning that hits its target and jumps to up to 3 more enemies nearby, for less.", iconColors=["#8098f0"],
          notes="It hits the target and up to 3 within 30 ft of it, rather than hopping enemy to enemy (format gaps)."))
frj = copy.deepcopy(GA["frjoltmg"]); frj["name"] = "Frost Blast"; frj["replaces"] = "slowmage"
add(dress(frj, "snowflake-1", "cast", [V("sparks", "cast", ICE, 0.4), V("shards", "impact", ICE, 0.7, on="target"), V("ring", "impact", ICE, 0.6, on="target", opacity=0.5)],
          [snd("frost", "cast", 0.04), snd("frostmnk-impact", "impact")],
          "An instant blast of ice that chills the enemy to half speed for 6 s, and makes your next Ice Spear crit. Shares the blasts' cooldown.", iconColors=["#58b8e8"]))
sh = copy.deepcopy(GA["shjoltmg"]); sh["name"] = "Shocking Blast"; sh["replaces"] = "cutshmag"
sh["effects"][0]["softCap"] = 5
sh["effects"][0]["max"] = 5
sh["effects"][1]["lockout"] = 4
add(dress(sh, "lightning-arc", "cast", [V("sparks", "cast", STORM, 0.5), V("bolt", "impact", STORM, 0.7, on="target", texture="lightning"), V("shockwave", "impact", STORM, 1.0, on="target", opacity=0.5)],
          [snd("lightning", "cast", 0.04), snd("lightnin-impact", "impact", 0.06)],
          "An instant blast of lightning that hurts up to 5 enemies within 15 ft of its target, and interrupts the target. Shares the blasts' cooldown.", iconColors=["#8098f0"],
          notes="Area damage past 5 should shrink by the square root; the engine shares by count, so it's capped at 5 here (format gaps 2)."))
rs = copy.deepcopy(GA["rstormmg"])
add(dress(rs, "lightning-storm", "castOverhead", [V("swirl", "impact", STORM, 1.0, on="caster", opacity=0.5), V("sparks", "impact", STORM, 0.8, on="caster")],
          [snd("stormmnk-impact", "impact")],
          "For 15 s you cast 40% faster. 3 min cooldown.", iconColors=["#8098f0"]))
qk = copy.deepcopy(GA["quakemag"]); qk["name"] = "Shatter"
add(dress(qk, "earth-crack", "castGround", [V("glow", "cast", EARTH, 0.5, opacity=0.5), V("decal", "impact", EARTH, 1.0, on="target", radius=15, opacity=0.6),
                                             V("shards", "impact", EARTH, 1.2, on="target", radius=12, count=18)],
          [snd("ston1mnk-release", "cast", 0.04), snd("stonemnk-impact", "impact", 0.06)],
          "Breaks the ground under enemies within 15 ft of the target: for 8 s they take damage each second and move slower.", iconColors=["#b08040"],
          notes="Built as a debuff on each enemy around the target, as tuned, rather than a patch of ground. Area damage past 5 should shrink by the square root, which a debuff on each can't do yet (format gaps 2)."))
sn = copy.deepcopy(GA["sentinmg"])
add(dress(sn, "fire-silhouette", "castGround", [V("glow", "cast", FIRE, 0.6, opacity=0.6), V("flare", "impact", FIRE, 0.8, on="target", opacity=0.6), V("embers", "impact", FIRE, 0.7, on="target")],
          [snd("embermnk-release", "cast", 0.04), snd("fire", "impact", 0.06)],
          "Plants a fire sentinel that throws fire at your target every 1.5 s for 10 s.", iconColors=["#e05828"],
          notes="Stand-in, as tuned: a burn on the target. The intended form is a still summon that casts its own fire bolt (format gaps)."))
add(dress({"id": "gustmage", "name": "Gust", "level": 50, "target": "self", "school": "nature",
           "effects": [{"type": "move", "affects": "enemies", "radius": 30, "kind": "knockback", "distance": 25, "height": 4}],
           "tags": ["spell", "utility"], "cooldown": 30, "cost": M(4)},
          "wind-slap", "shout", [V("shockwave", "impact", ["#d0e8ff", "#ffffff"], 1.4, on="caster", opacity=0.5), V("smoke", "impact", ["#d0e8ff", "#ffffff"], 1.2, on="caster", count=16, opacity=0.3)],
          [snd("gust0000-release", "cast", 0.04), snd("gust0000-impact", "impact")],
          "Throws back every enemy within 30 ft of you.", notes="Not tuned."))
bts = copy.deepcopy(GA["btstormm"])
add(dress(bts, "tornado", "castBig", [V("swirl", "impact", STORM, 1.3, on="caster", opacity=0.6), V("sparks", "impact", STORM, 1.0, on="caster"), V("shockwave", "impact", STORM, 1.2, on="caster", opacity=0.4)],
          [snd("callstor-impact", "impact", 0.06), snd("thunderb-impact", "impact", 0.05, delay=0.2)],
          "For 20 s you can cast on the move, each blast has its own cooldown, and Flame and Frost Blast do half again as much. 3 min cooldown.", iconColors=["#8098f0"]))

# ---------------------------------------------------------------- Blood
spray = copy.deepcopy(GA["bsprymag"]); spray["replaces"] = "slowmage"
add(dress(spray, "bleeding-wound", "cast", [V("glow", "cast", BLOOD, 0.4, opacity=0.5), V("motes", "impact", BLOODHI, 0.8, on="target", gravity=2, count=16), V("smoke", "impact", BLOOD, 0.6, on="target", count=8, opacity=0.4)],
          [snd("sapdrain-impact", "impact", 0.05), snd("feedoncl-impact", "impact", 0.04, delay=0.1)],
          "Sprays blood on the target and up to 2 enemies beside it, slowing them for 6 s and healing you a little.", iconColors=["#c02838"],
          notes="Its name isn't checked against other works yet."))
P = B
pulse_tick = P["pulse"] / 4
add(dress({"id": "pulsemag", "name": "Pulse", "level": 10, "target": "ally", "range": 120, "school": "shadow",
           "effects": [{"type": "status", "affects": "target", "status": "spulsemg"}], "tags": ["spell", "heal", "hot"],
           "cost": M(P["pulsec"] * 100), "levelCurve": K},
          "heart-drop", "castOnAlly", [V("glow", "cast", BLOOD, 0.3, opacity=0.5), V("motes", "impact", BLOODHI, 0.6, direction="up", gravity=-1.2, count=8)],
          [snd("flow0000-release", "cast", 0.035), snd("flowimnk-impact", "impact", 0.05)],
          "An instant heal over time: 30% of a tank's health over 12 s. Healing it can't use flows back to you as health.", iconColors=["#c02838"],
          notes="The name isn't decided. " + KNOTE))
tr_tick = 0.40 / 3
add(dress({"id": "trnsfmag", "name": "Transfusion", "level": 10, "target": "ally", "range": 120, "school": "shadow",
           "effects": [heal(tr_tick)], "tags": ["spell", "heal"], "replaces": "bolstmag",
           "channel": {"duration": 3, "ticks": 3}, "cost": M(17),
           "levelCurve": [[l, round(k * (0.75 if l < 20 else 1), 3)] for l, k in K]},
          "chained-heart", "castChannel", [V("ribbon", "channel", BLOODHI, 0.6, duration="cast"), V("motes", "channel", BLOOD, 0.7, on="target", rate=6, duration="cast", direction="up")],
          [snd("tide0000-channelLoop", "channel", 0.03, loop=True, pitch=0.8), snd("mend0000-impact", "impact", 0.04)],
          "Channel your blood into an ally for 3 s, healing 40% of a tank's health (30% before level 20), a third each second.", iconColors=["#c02838"],
          notes="The name isn't decided. " + KNOTE))
add(dress({"id": "restrmag", "name": "Restart", "level": 10, "target": "ally", "range": 120, "school": "shadow",
           "effects": [{"type": "resurrect", "affects": "target", "health": 50}], "tags": ["spell", "utility"],
           "castTime": 8, "cost": M(20), "requires": [{"inCombat": False}]},
          "heart-beats", "pray", [V("glow", "cast", BLOODHI, 0.8, opacity=0.5), V("ring", "impact", BLOODHI, 1.0, on="target", opacity=0.5)],
          [snd("awakencl-windup", "cast", 0.035), snd("awakencl-impact", "impact")],
          "Out of combat, starts a dead ally's heart again, with half their health.", iconColors=["#c02838"]))
sacw = P["saccost"]
add(dress({"id": "sacrfmag", "name": "Sacrifice", "level": 12, "target": "ally", "range": 120, "school": "shadow",
           "effects": [{"type": "damage", "affects": "self", "amount": {"maxHealth": sacw}}, heal(0.30)],
           "tags": ["spell", "heal"], "noCrit": True, "cooldown": P["saccd"], "levelCurve": K,
           "requires": [{"health": "self", "above": 50}, {"targetIs": "other"}]},
          "cut-palm", "castOnAlly", [V("flare", "cast", BLOOD, 0.6, on="caster", opacity=0.6), V("motes", "impact", BLOODHI, 1.0, direction="up", gravity=-1.5, count=16), V("ring", "impact", BLOOD, 0.7, opacity=0.5)],
          [snd("feedoncl-impact", "cast", 0.04), snd("heal", "impact", 0.06)],
          "Spend 30% of your own health on a big instant heal on another ally: 30% of a tank's health. No mana. 12 s cooldown.", iconColors=["#c02838"],
          notes="Stand-in: health costs aren't in the format (format gaps 6), so it damages you and needs you above 50%, which keeps you above 20%. The plan's 'takes only what's above 20%' isn't expressible. " + KNOTE))
add(dress({"id": "dpulsmag", "name": "Deep Pulse", "level": 24, "target": "ally", "range": 120, "school": "shadow",
           "effects": [{"type": "status", "affects": "target", "status": "sdpulsmg"}], "tags": ["spell", "heal", "hot"], "cost": M(10), "levelCurve": K},
          "heart-plus", "castOnAlly", [V("glow", "cast", BLOOD, 0.5, opacity=0.5), V("motes", "impact", BLOODHI, 0.9, direction="up", gravity=-1.2, count=12), V("ring", "impact", BLOOD, 0.6, opacity=0.4)],
          [snd("flow0000-windup", "cast", 0.035), snd("flow0000-impact", "impact", 0.05)],
          "A stronger, longer heal over time: 60% of a tank's health over 18 s. On one ally at a time.", iconColors=["#c02838"], notes=KNOTE))
add(dress({"id": "redrnmag", "name": "Red Rain", "level": 30, "target": "self", "school": "shadow",
           "effects": [{"type": "heal", "affects": "allies", "radius": 40, "amount": {"spellPower": 0.07}}],
           "tags": ["spell", "heal"], "channel": {"duration": 3, "ticks": 3}, "cost": M(P["rainc"] * 100), "levelCurve": K},
          "drop", "castChannel", [V("motes", "channel", BLOODHI, 1.6, on="caster", radius=30, rate=20, duration="cast", gravity=3),
                                  V("decal", "channel", BLOOD, 1.0, on="caster", radius=30, duration="cast", opacity=0.3)],
          [snd("monsoon0-release", "cast", 0.04), snd("tide0000-channelLoop", "channel", 0.03, loop=True)],
          "Channel a rain of blood for 3 s, healing everyone in your party within 40 ft by 7% of a tank's health each second.", iconColors=["#c02838"],
          notes="The name isn't decided. " + KNOTE))
add(dress({"id": "rheartmg", "name": "Racing Heart", "level": 50, "target": "self", "school": "shadow",
           "effects": [{"type": "status", "affects": "self", "status": "srheartm"}], "tags": ["spell", "cooldown"], "cooldown": P["rhcd"], "gcd": 0},
          "heart-beats", "castSelf", [V("ring", "impact", BLOODHI, 0.9, on="caster", opacity=0.5), V("flare", "impact", BLOOD, 0.8, on="caster", opacity=0.5)],
          [snd("low-rush", "impact", 0.05)],
          "For 4 s your heals over time tick 1.75 times as often. 30 s cooldown.", iconColors=["#c02838"]))
add(dress({"id": "sheartmg", "name": "Second Heart", "level": 60, "target": "ally", "range": 120, "school": "shadow",
           "effects": [{"type": "status", "affects": "target", "status": "sshearmg"}], "tags": ["spell", "cooldown"], "cooldown": 300, "gcd": 0},
          "heart-wings", "castOnAlly", [V("glow", "cast", BLOODHI, 0.6, opacity=0.5), V("shield", "impact", BLOODHI, 0.7, opacity=0.3), V("motes", "impact", BLOODHI, 0.8, direction="up", count=14)],
          [snd("echoincl-impact", "impact")],
          "For 10 s, an ally who would die is healed to half health instead. 5 min cooldown.", iconColors=["#c02838"]))

# ---------------------------------------------------------------- statuses
S = {}


def st(s):
    S[s["id"]] = s
    return s


def keep(i, **k):
    s = copy.deepcopy(GS[i]); s.update(k)
    for e in s["effects"]:
        if e.get("stat") == "moveSpeed":
            e["stat"] = "movementSpeed"
    if s.get("icon") == "fire":
        s.pop("icon")
    if s.get("description") == s["name"]:
        s.pop("description")
    return st(s)


aura = lambda effect, c, **k: {"effect": effect, "colors": c, "scale": 0.6, "opacity": 0.3, "duration": "status", **k}
keep("selemmag"); keep("sbloodmg")
keep("sbslowmg", icon="bleeding-wound", description="Moving slower.", dispel="magic")
st({"id": "sslowmag", "name": "Slow", "kind": "debuff", "icon": "snail", "description": "Moving at half speed.", "dispel": "magic", "duration": 10,
    "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}], "aura": aura("motes", ARC, rate=2)})
keep("smastmag", description="Elemental: your spells do more to an enemy you've burned or chilled, and twice that to one that's both. Blood: your heals over time heal more on allies under 75% health.")
S["smastmag"]["effects"].append({"type": "stat", "stat": "healingDone", "categories": ["hot"], "multiply": 1, "mastery": 2.0,
                                 "when": [{"status": "sbloodmg", "on": "self"}, {"health": "target", "below": 75}]})
S["smastmag"]["notes"] = "Each part is gated on its spec's status. Blood's part is sized from the heal model (twice mastery on a hurt ally's heals over time); whether the engine judges the ally's health on each tick is untested."
fc = keep("sfreecrt", description="An Ice Spear crit makes your next spell free.")
fc["effects"][0]["when"] = [{"status": "selemmag", "on": "self"}]
keep("sfreemag", icon="sparkles", description="Your next spell is free.")
keep("sburnmag", icon="fire-ray", description="Burning.", dispel="magic", aura=aura("embers", FIRE))
keep("sicermag", icon="ice-spear", description="Your next Ice Spear crits.")
keep("schilmag", icon="snowflake-1", description="Chilled: moving at half speed.", dispel="magic", aura=aura("motes", ICE, rate=2))
keep("squakemg", name="Shatter", icon="earth-crack", description="Hurt each second, and moving slower.")
keep("ssentimg", icon="fire-silhouette", description="A fire sentinel throws fire at it.", aura=aura("embers", FIRE))
keep("sstormmg", icon="lightning-storm", description="Casting 40% faster.", aura=aura("sparks", STORM))
keep("sbrightm", icon="sun-radiations", description="20% more chance to crit.")
b = keep("sbtsmag", icon="tornado", description="Casting on the move, each blast on its own cooldown, and Flame and Frost Blast harder.", aura=aura("swirl", STORM))
b["effects"].append({"type": "modify", "tag": "spell", "overrides": {"castWhileMoving": True}})
st({"id": "smendcmg", "name": "Mender's Charm", "kind": "buff", "icon": "linked-rings", "description": "5% more healing.", "duration": 3600,
    "effects": [{"type": "stat", "stat": "healingTaken", "multiply": 1.05}]})
st({"id": "snewtmag", "name": "Newt", "kind": "debuff", "icon": "frog", "description": "A newt.", "duration": 30, "dispel": "magic", "limit": 1,
    "breaksOn": ["damage"], "tags": ["polymorph"], "effects": [{"type": "control", "control": "incapacitate"}], "aura": aura("smoke", ["#7fd07f", "#e4e0ff"], rate=2)})
st({"id": "swardmag", "name": "Ward", "kind": "buff", "icon": "magic-shield", "description": "Soaking up damage.", "duration": 30,
    "effects": [{"type": "absorb", "amount": {"maxHealth": 0.2}}], "aura": aura("shield", ARC, opacity=0.25)})
st({"id": "ssilenmg", "name": "Silenced", "kind": "debuff", "icon": "silenced", "description": "Can't cast.", "duration": 1.5,
    "effects": [{"type": "control", "control": "silence"}]})
st({"id": "selsewmg", "name": "Elsewhere", "kind": "buff", "icon": "invisible", "description": "Elsewhere: nothing can hurt you, and you can't act.", "duration": 6,
    "effects": [{"type": "stat", "stat": "damageTaken", "multiply": 0}, {"type": "control", "control": "stun"}], "aura": aura("glow", ARC, opacity=0.5)})
pulse_amt = {"spellPower": round(pulse_tick, 4)}
st({"id": "spulsemg", "name": "Pulse", "kind": "buff", "icon": "heart-drop", "description": "Healing over time.", "duration": 12, "dispel": "magic", "stacking": "refresh",
    "effects": [{"type": "periodic", "every": 3, "does": "heal", "category": "hot", "amount": pulse_amt}], "aura": aura("motes", BLOODHI, direction="up", gravity=-0.4, rate=2)})
st({"id": "sdpulsmg", "name": "Deep Pulse", "kind": "buff", "icon": "heart-plus", "description": "Healing over time.", "duration": 18, "dispel": "magic", "stacking": "refresh", "limit": 1,
    "effects": [{"type": "periodic", "every": 3, "does": "heal", "category": "hot", "amount": {"spellPower": round(0.60 / 6, 4)}}], "aura": aura("motes", BLOOD, direction="up", gravity=-0.4, rate=3)})
HOTS = ["spulsemg", "sdpulsmg", "slpulsmg"]
st({"id": "srheartm", "name": "Racing Heart", "kind": "buff", "icon": "heart-beats", "description": "Your heals over time tick 1.75 times as often.", "duration": P["rhd"],
    "effects": [{"type": "modify", "statuses": HOTS, "change": "tickRate", "multiply": P["rhm"]}], "aura": aura("ring", BLOODHI)})
st({"id": "sshearmg", "name": "Second Heart", "kind": "buff", "icon": "heart-wings", "description": "If you would die, you're healed to half health instead.", "duration": 10,
    "effects": [{"type": "trigger", "on": "wouldDie", "effect": {"type": "heal", "affects": "holder", "amount": {"maxHealth": 0.5}}}], "aura": aura("shield", BLOODHI, opacity=0.2)})
st({"id": "spbackmg", "name": "Pulse flows back", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "overheal", "statuses": ["spulsemg", "slpulsmg"], "effect": {"type": "heal", "affects": "self", "amount": {"shareOfTrigger": P["pback"]}},
                 "when": [{"status": "sbloodmg", "on": "self"}]}],
    "notes": "Pulse's spare healing flows back to the Blood mage as health. Whether an overheal trigger sees the spare of a heal over time on someone else is to test."})
st({"id": "sextndmg", "name": "Transfusion lengthens heals over time", "kind": "hidden",
    "description": "Each second of Transfusion adds 1 s to your Pulse and Deep Pulse on that ally, up to their full length.",
    "effects": [{"type": "modify", "abilities": ["trnsfmag"], "addEffects": [{"type": "extend", "affects": "target", "status": "spulsemg", "seconds": 1, "maxShare": 1},
                                                                              {"type": "extend", "affects": "target", "status": "sdpulsmg", "seconds": 1, "maxShare": 1}],
                 "when": [{"status": "sbloodmg", "on": "self"}]}],
    "notes": "maxShare caps how far past its full length it goes, not that it stops at full length. Close enough for the draft."})
st({"id": "sdecoymg", "name": "Decoy", "kind": "hidden", "effects": [{"type": "none"}]})

# Elemental talent helpers and talents, as tuned, with today's names
rn = {"squak2mg": "Shatter", "swildfmg": "Spreading Embers", "sfjupmag": "Flame Blast lately"}
for i in ["sbficemg", "sbffirmg", "sinstspm", "skindlmg", "swildfmg", "sfjupmag", "sbrkgdmg", "squak2mg", "ssstrmmg"]:
    s = keep(i)
    if i in rn:
        s["name"] = rn[i]
TAL = {}
for tier, l in GT.items():
    for tid, t in l.items():
        s = keep(tid)
TN = {"twildfmg": "Spreading Embers", "tlongqmg": "Rolling Shatter"}
for i, n in TN.items():
    S[i]["name"] = n
S["tssentmg"]["notes"] = "Stand-in, as tuned: each Fire Sentinel gives a short burst of haste in place of starting Rising Storm, since castAbility doesn't start Rising Storm's cooldown. The Rising Storm button stays (format gaps 4)."
S["tkindlmg"]["notes"] = "The Flame Blast button stays: a talent can't take one away (format gaps 4)."

# new Elemental talents (Ward and movement tiers)
st({"id": "tcwardmg", "name": "Cold Ward", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "takeDamage", "hit": "melee", "when": [{"status": "swardmag", "on": "self"}],
                 "effect": {"type": "status", "affects": "target", "status": "schilmag"}}],
    "notes": "Whether the trigger's target is the attacker is to test."})
st({"id": "twwardmg", "name": "Warm Ward", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "statusExpires", "statuses": ["swardmag"], "effect": {"type": "heal", "affects": "self", "amount": {"maxHealth": 0.1}}}],
    "notes": "Heals half of Ward's full size, not what's left of it (format gaps)."})
st({"id": "trwardmg", "name": "Ready Ward", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "wouldFallBelow", "threshold": 50, "cooldown": 20, "effect": {"type": "castAbility", "affects": "self", "ability": "wardmage"}}],
    "notes": "Auto-cast stand-in: the trigger has Ward's 20 s cooldown of its own, since castAbility doesn't start Ward's (format gaps)."})
st({"id": "tcstepmg", "name": "Cold Step", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["astepmag"], "addEffects": [{"type": "status", "affects": "enemies", "around": "self", "radius": 12, "status": "schilmag"}]}],
    "notes": "The chill lands as you go, which may be where you land rather than where you left; to test."})
st({"id": "tmflammg", "name": "Moving Flame", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "cast", "abilities": ["astepmag"], "effect": {"type": "status", "affects": "self", "status": "smflammg"}}]})
st({"id": "smflammg", "name": "Moving Flame", "kind": "buff", "icon": "fireball", "description": "Your next Fireball can be cast on the move.", "duration": 10,
    "consumedBy": {"abilities": ["fireball"], "uses": 1}, "effects": [{"type": "modify", "abilities": ["fireball"], "overrides": {"castWhileMoving": True}}]})
st({"id": "tslipfmg", "name": "Slip Free", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["astepmag"], "addEffects": [{"type": "dispel", "affects": "self", "dispels": ["stun", "fear", "incapacitate", "disorient", "slow"], "count": 5}]}],
    "notes": "Nothing can be used while stunned or controlled yet (format gaps 3), so for now it only frees you from slows and what's left."})

# Blood talents
st({"id": "tcwounmg", "name": "Closed Wound", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["sacrfmag"], "addEffects": [{"type": "status", "affects": "self", "status": "spulsemg"}]}]})
st({"id": "tbpricmg", "name": "Blood Price", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "cast", "abilities": ["sacrfmag"], "effect": {"type": "status", "affects": "self", "status": "sbpricmg"}}]})
st({"id": "sbpricmg", "name": "Blood Price", "kind": "buff", "icon": "cut-palm", "description": "Your next Transfusion costs no mana.", "duration": 15,
    "consumedBy": {"abilities": ["trnsfmag"], "uses": 1}, "effects": [{"type": "modify", "abilities": ["trnsfmag"], "change": "cost", "multiply": 0}]})
bb = P["bbm"]
st({"id": "tbbloomg", "name": "Borrowed Blood", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["sacrfmag"], "overrides": {
        "effects": [{"type": "damage", "affects": "self", "amount": {"maxHealth": round(sacw * bb, 3)}}, heal(0.30)],
        "requires": [{"health": "self", "above": round(20 + sacw * bb * 100)}, {"targetIs": "other"}]}}]})
st({"id": "toveinmg", "name": "Open Vein", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["trnsfmag"], "change": "cost", "multiply": P["cwm"]},
                {"type": "modify", "abilities": ["trnsfmag"], "addEffects": [{"type": "damage", "affects": "self", "amount": {"maxHealth": 0.02}, 
                                                                              "when": [{"health": "self", "above": 26}]}]}],
    "notes": "Stand-in: 2% of your health each second of the channel, 6% in all, while you're above 26% (format gaps 6)."})
st({"id": "tfcourmg", "name": "Full Course", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "statusExpires", "statuses": ["spulsemg"], "effect": {"type": "resource", "affects": "caster", "resource": "mana",
                 "amount": {"shareOf": {"of": "maxResource", "resource": "mana", "share": round(P["fcr"] * P["pulsec"], 4)}}}}],
    "notes": "Whether this fires for a Pulse running out on someone else is to test."})
st({"id": "tspulsmg", "name": "Slow Pulse", "kind": "hidden",
    "effects": [{"type": "modify", "statuses": ["spulsemg"], "change": "duration", "multiply": 2},
                {"type": "modify", "statuses": ["spulsemg"], "change": "amount", "multiply": round(P["spm"] / 2, 3)}]})
st({"id": "twflowmg", "name": "Walking Flow", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["trnsfmag"], "overrides": {"castWhileMoving": True}}],
    "notes": "Walking slowly while channeling isn't expressible; you walk at your usual speed."})
st({"id": "tstepbmg", "name": "Step Between", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["astepmag"], "addEffects": [{"type": "status", "affects": "allies", "around": "self", "radius": 15, "status": "spulsemg"}]}],
    "notes": "Lands as you go; whether that's where you left or where you land is to test."})
st({"id": "trflowmg", "name": "Rising Flow", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "heal", "abilities": ["trnsfmag"], "effect": {"type": "status", "affects": "self", "status": "srflowmg"}}],
    "notes": "Each second of Transfusion stacks a short buff to it; held on another ally it carries over, which the plan doesn't intend."})
st({"id": "srflowmg", "name": "Rising Flow", "kind": "hidden", "duration": 2, "stacking": "stack", "maxStacks": P["rfn"],
    "effects": [{"type": "modify", "abilities": ["trnsfmag"], "change": "healing", "multiply": round(1 + P["rfx"], 3)}]})
st({"id": "tsflowmg", "name": "Split Flow", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["trnsfmag"], "addEffects": [{"type": "heal", "affects": "allies", "holding": ["spulsemg"], "exceptTarget": True,
                                                                              "amount": {"spellPower": round(tr_tick * P["sfx"], 4)}}]}]})
st({"id": "tlpulsmg", "name": "Lingering Pulse", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["trnsfmag"], "addEffects": [{"type": "status", "affects": "target", "status": "slpulsmg"}]}]})
st({"id": "slpulsmg", "name": "Pulse", "kind": "buff", "icon": "heart-drop", "description": "Healing over time.", "duration": 12, "dispel": "magic", "stacking": "refresh",
    "effects": [{"type": "periodic", "every": 3, "does": "heal", "category": "hot", "amount": {"spellPower": round(pulse_tick * P["lpm"], 4)}}],
    "aura": aura("motes", BLOODHI, direction="up", gravity=-0.4, rate=2), "notes": "Lingering Pulse's: a Pulse at 60%."})
st({"id": "tfevermg", "name": "Fever", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["sacrfmag"], "change": "cooldown", "multiply": 0, "when": [{"status": "srheartm", "on": "self"}]}]})
st({"id": "tsrainmg", "name": "Soaking Rain", "kind": "hidden",
    "effects": [{"type": "modify", "abilities": ["redrnmag"], "addEffects": [
        {"type": "extend", "affects": "allies", "radius": 40, "status": "spulsemg", "seconds": round(12 * P["soext"] / 3, 2)},
        {"type": "extend", "affects": "allies", "radius": 40, "status": "sdpulsmg", "seconds": round(18 * P["soext"] / 3, 2)}]}]})
st({"id": "tsheartm", "name": "Startled Heart", "kind": "hidden",
    "effects": [{"type": "trigger", "on": "allyHealthBelow", "threshold": 35, "cooldown": P["rhcd"], "effect": {"type": "castAbility", "affects": "self", "ability": "rheartmg"}}],
    "notes": "Auto-cast stand-in (format gaps); it fires for any ally getting low, not only one with your Pulse, and the button stays (format gaps 4)."})


# ---------------------------------------------------------------- talents
def tal(i, name, spec, desc, status, ability=None):
    t = {"id": i, "name": name, "grants": [{"status": status, **({"spec": spec} if spec else {})}]}
    if spec:
        t["specializations"] = {spec: desc}
    else:
        t["description"] = desc
    return t


E_, B_ = "elemental", "blood"
talents = {
    "15": [tal("tbackfmg", "Back and Forth", E_, "Fireball makes your next Ice Spear hit harder, and Ice Spear does the same for Fireball.", "tbackfmg"),
           tal("tsecspmg", "Second Spear", E_, "When Ice Spear crits, your next Ice Spear is instant.", "tsecspmg"),
           tal("tkindlmg", "Kindling", E_, "Fireball leaves a weaker burn by itself.", "tkindlmg"),
           tal("tcwounmg", "Closed Wound", B_, "Sacrifice also puts a Pulse on you, to win back what it cost.", "tcwounmg"),
           tal("tbpricmg", "Blood Price", B_, "Sacrifice makes your next Transfusion cost no mana.", "tbpricmg"),
           tal("tbbloomg", "Borrowed Blood", B_, "Sacrifice costs much less health.", "tbbloomg")],
    "25": [tal("tcwardmg", "Cold Ward", E_, "Anything that hits you in melee while Ward is up is chilled.", "tcwardmg"),
           tal("twwardmg", "Warm Ward", E_, "When Ward runs out before it breaks, it heals you.", "twwardmg"),
           tal("trwardmg", "Ready Ward", E_, "Ward goes up by itself if a hit would take you below half health while it's ready.", "trwardmg"),
           tal("toveinmg", "Open Vein", B_, "Transfusion costs half the mana, and a little of your health.", "toveinmg"),
           tal("tfcourmg", "Full Course", B_, "A Pulse that runs out by itself gives back some of its mana.", "tfcourmg"),
           tal("tspulsmg", "Slow Pulse", B_, "Pulse lasts twice as long. It heals less each second, but more in all.", "tspulsmg")],
    "35": [tal("tcstepmg", "Cold Step", E_, "Arcane Step chills every enemy near where you left.", "tcstepmg"),
           tal("tmflammg", "Moving Flame", E_, "After Arcane Step, you can cast your next Fireball while moving.", "tmflammg"),
           tal("tslipfmg", "Slip Free", None, "Arcane Step also frees you from stuns, fears and other loss of control, and removes slows.", "tslipfmg"),
           tal("twflowmg", "Walking Flow", B_, "You can walk while you channel Transfusion.", "twflowmg"),
           tal("tstepbmg", "Step Between", B_, "Arcane Step puts a Pulse on allies near where you land.", "tstepbmg")],
    "45": [tal("twildfmg", "Spreading Embers", E_, "Forked Bolt on a burning enemy spreads the burn to everything it jumps to.", "twildfmg"),
           tal("tbrokgmg", "Broken Ground", E_, "Forked Bolt jumps to two more enemies if its target is slowed by Shatter.", "tbrokgmg"),
           tal("tlongqmg", "Rolling Shatter", E_, "Shatter lasts twice as long, on a longer cooldown.", "tlongqmg"),
           tal("trflowmg", "Rising Flow", B_, "Transfusion heals more the longer you hold it.", "trflowmg"),
           tal("tsflowmg", "Split Flow", B_, "Transfusion also heals every ally who has your Pulse, for much less.", "tsflowmg"),
           tal("tlpulsmg", "Lingering Pulse", B_, "Transfusion leaves a Pulse on the ally by itself.", "tlpulsmg")],
    "55": [tal("tstfrtmg", "Stormfront", E_, "During Rising Storm, each Fireball also sends out a weaker Forked Bolt.", "tstfrtmg"),
           tal("tqsentmg", "Quick Sentinel", E_, "Each of your crits makes Fire Sentinel throw fire at once.", "tqsentmg"),
           tal("tssentmg", "Storm Sentinel", E_, "Fire Sentinel also starts Rising Storm.", "tssentmg"),
           tal("tfevermg", "Fever", B_, "During Racing Heart, Sacrifice has no cooldown.", "tfevermg"),
           tal("tsrainmg", "Soaking Rain", B_, "Red Rain makes your heals over time last longer on everyone it heals.", "tsrainmg"),
           tal("tsheartm", "Startled Heart", B_, "Racing Heart goes off by itself when an ally gets low.", "tsheartm")]}

units = [{"id": "udecoymg", "name": "Decoy", "description": "An image of a mage that draws enemies to it.", "creatureType": "elemental",
          "look": {"body": "wisp", "coloration": "blue", "scale": 1.0}, "speed": 0, "power": {"spellPower": 0, "health": 0.3},
          "abilities": ["dtauntmg"], "autocast": ["dtauntmg"], "areaDamageTaken": 1,
          "notes": "Its look is a placeholder until there's a copy-the-caster look."}]
add({"id": "dtauntmg", "name": "Decoy's Lure", "level": 40, "target": "self", "description": "Draws enemies nearby to the decoy.", "icon": "shadow-follower",
     "effects": [{"type": "taunt", "affects": "enemies", "radius": 30, "duration": 6}], "cooldown": 6, "gcd": 0, "tags": ["utility"], "animation": "none"})

ele = ["fireball", "fjoltmag", "forkmage", "ispearmg", "frjoltmg", "shjoltmg", "rstormmg", "quakemag", "sentinmg", "gustmage", "btstormm"]
blood = ["bsprymag", "pulsemag", "trnsfmag", "restrmag", "sacrfmag", "dpulsmag", "redrnmag", "rheartmg", "sheartmg"]
order = ["bboltmag", "bsnapmag", "slowmage", "bolstmag", "mendcmag", "newtmage", "conjwmag", "wardmage", "astepmag", "cutshmag", "unweamag", "silenmag",
         "bmomentm", "elsewmag", "decoymag", "drawinmg"] + ele + blood + ["dtauntmg"]
for a in A.values():
    if a.get("cooldownGroup") == "jolt":
        a["cooldownGroup"] = "blast"
assert set(order) == set(A), set(A) ^ set(order)
rec = {
    "id": "mage", "name": "Mage",
    "description": "A caster in cloth who spends only mana. Levels 1 to 9 are plain magic: force, wards and tricks. At 10 a mage takes up the elements, or blood and healing.",
    "colors": {"major": "#3a2f7a", "minor": "#c9d4ff"},
    "primaryStats": ["intellect"],
    "resources": [{"key": "mana", "name": "Mana", "kind": "mana", "color": "#5a7fd8"}],
    "armor": [{"type": "cloth", "level": 1}],
    "weapons": ["staff", "dagger", "wand"], "offhands": ["orb"],
    "startingGear": {"weapon": "staff", "offhand": "none"},
    "levelCurve": g["levelCurve"], "autoAttackCurve": g["autoAttackCurve"],
    "abilities": [A[i] for i in order],
    "statuses": list(S.values()),
    "units": units,
    "specializations": [
        {"id": "elemental", "name": "Elemental", "role": "damage", "status": "selemmag",
         "description": "Fire and ice mostly, with some wind and earth. Three blasts share one short cooldown, so you pick which the moment needs, and fire and ice each set up the next hit.",
         "abilities": ele},
        {"id": "blood", "name": "Blood", "role": "healer", "status": "sbloodmg",
         "description": "The healer. Heals over time do most of the work, and Transfusion keeps them going. Sacrifice trades your own health for a big heal, and keeps Bolt and Snap for fighting alone.",
         "abilities": blood}],
    "talents": talents,
    "passives": [{"status": "sfreecrt", "level": 22}, {"status": "sextndmg", "level": 22}, {"status": "spbackmg", "level": 10}],
    "mastery": {"name": "Arcana", "description": "Elemental: your spells do more to an enemy you've burned or chilled, and twice that to one that's both. Blood: your heals over time heal more on allies under 75% health.", "status": "smastmag"},
    "notes": "Draft stock Mage, 2026-12-19. Design: plans/classes-simple-four-mage.md. Elemental's and Blood's fighting numbers are tuned in the combat sim (gen_mage.py, ele_final12); Blood's heals come from its heal model (blood_final9). Abilities marked 'not tuned' have placeholder numbers.",
}
json.dump(rec, open(OUT, "w"), indent=1)
print(len(rec["abilities"]), "abilities,", len(rec["statuses"]), "statuses")
