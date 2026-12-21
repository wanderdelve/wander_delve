"""Builds the draft Druid class record for the stock-system package from gen_dru.py's output
(run gen_dru.py with druid_final10.json first). Writes tmp/packages/stock-system/records/classes/druid.json."""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.environ.get("DRU_SRC", f"{HERE}/dru/main/stock-system/records/classes/druid.json")
SIM = bool(os.environ.get("DRU_SIM"))  # keeps the sim-only full-pool helper, for measuring the record as it ships
OUT = sys.argv[1] if len(sys.argv) > 1 else f"{HERE}/../packages/stock-system/records/classes/druid.json"
SOUNDS = set(open(os.environ.get("SOUNDS", "/private/tmp/claude-503/s/168756395442/scratchpad/sounds.txt")).read().split())

text = open(SRC).read()
for a, b in [("clawxdru", "scratdru"), ("tdclawdr", "tdscradr"), ("sclawrdr", "sscrardr")]:
    text = text.replace(f'"{a}"', f'"{b}"')
text = text.replace('"moveSpeed"', '"movementSpeed"')
C = json.loads(text)

# ---------- colours ----------
GREEN = ["#5fae4e", "#e4f6c8"]
BARK = ["#7a5a2e", "#a8c858"]
GOLD = ["#e8b850", "#fff2c0"]
FANG = ["#9a2e22", "#e8c090"]
MOON = ["#c03028", "#ffd0b0"]
WATER = ["#3fb0c0", "#e2fbff"]

# ---------- curves ----------
OLD_CLASS = [[1, 2.1], [3, 1.79], [5, 1.53], [8, 1.32], [10, 1]]
OLD_SPRING = [[10, 1.215], [15, 1.2], [20, 1.092], [25, 1.181], [30, 1.126], [35, 1.078], [40, 1.024], [45, 0.965], [50, 0.97], [55, 0.924], [60, 0.911]]
CLASS_CURVE = 0.7  # gen_dru's flat class curve


def at(curve, l):
    if l <= curve[0][0]:
        return curve[0][1]
    for (a, x), (b, y) in zip(curve, curve[1:]):
        if a <= l <= b:
            return x + (y - x) * (l - a) / (b - a)
    return curve[-1][1]


LV = [1, 3, 5, 8, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60]
HEAL_CURVE = [[l, round(at(OLD_CLASS, l) * (at(OLD_SPRING, l) if l >= 10 else 1) / CLASS_CURVE, 3)] for l in LV]
DEEP_CURVE = [[l, round(v * (0.75 if l <= 15 else 1), 3)] for l, v in HEAL_CURVE]
# Measured on the shipped record (dru_hsize.py, 2026-12-20): what multiplies each curve point so Mend heals 20% of a
# same-level tank and Deep Mend 30% (to 15) and 40% (from 20), as the heal model has them.
_CAL = json.load(open(f"{HERE}/dru_healcal.json"))
HEAL_CURVE = [[l, round(v * _CAL["heal"][str(l)], 3)] for l, v in HEAL_CURVE]
DEEP_CURVE = [[l, round(v * _CAL["deep"].get(str(l), _CAL["heal"][str(l)]), 3)] for l, v in DEEP_CURVE]
K = 1.764 / 0.4  # spell power per share of a same-level tank's health, from the old Spring's main heal


def tank(share):
    return {"spellPower": round(K * share, 4)}


HEAL_NOTE = "Sized in the engine on this record (dru_hsize.py): Mend heals 20% of a same-level tank, Deep Mend 40% (30% before 20), as the heal model has them; heals over time and shields share the curve."

# ---------- look helpers ----------


def snd(name, when, vol=None):
    assert name in SOUNDS, name
    v = vol or {"cast": 0.05, "launch": 0.05, "impact": 0.06}.get(when, 0.05)
    if name.endswith("-windup"):
        v = 0.035
    return {"sound": f"stock-sounds:{name}", "when": when, "volume": v, "pitchVariation": 0.05 if when == "impact" else 0.03}


def vis(effect, when, colors, **k):
    return {"effect": effect, "when": when, "colors": colors, **k}


def slash(c, s=0.6):
    return vis("slash", "impact", c, scale=s)


def shards(c, n=6, s=0.4, **k):
    return vis("shards", "impact", c, scale=s, count=n, **k)


def motes(c, when="impact", on="target", rate=18, radius=1.2, dur=0.7, tex="star", grav=-1.5):
    return vis("motes", when, c, on=on, duration=dur, rate=rate, radius=radius, gravity=grav, lifetime=1, texture=tex)


def glow(c, s=0.5):
    return vis("glow", "cast", c, on="caster", scale=s, opacity=0.35, duration="cast")


LOOK = {
    # Fang
    "scratdru": dict(icon="claw-slashes", animation="attack", clipSpeed=1.2, visuals=[slash(FANG), shards(FANG)], sounds=[snd("thornmau-release", "cast"), snd("thornmau-impact", "impact")]),
    "tearxdru": dict(icon="open-wound", animation="attack", visuals=[slash(FANG, 0.7), motes(FANG, rate=12, radius=0.8, dur=0.5, tex="dot", grav=2)], sounds=[snd("sic00000-release", "cast"), snd("sic00000-impact", "impact")]),
    "bitexdru": dict(icon="sharp-smile", animation="bigAttack", pause=0.08, shake=0.3, visuals=[vis("burst", "impact", FANG, scale=0.6), shards(FANG, 14, 0.9)], sounds=[snd("savagebl-release", "cast"), snd("savagebl-impact", "impact")]),
    "lungedru": dict(icon="leapfrog", animation="none", visuals=[vis("ribbon", "cast", FANG, on="caster", length=0.4, width=0.6), slash(FANG, 0.5)], sounds=[snd("vineleap-release", "cast"), snd("vineleap-impact", "impact")]),
    "bleeddru": dict(icon="dripping-blade", animation="bigAttack", pause=0.08, shake=0.3, visuals=[slash(FANG, 0.9), motes(FANG, rate=24, radius=1.2, dur=0.8, tex="dot", grav=3)], sounds=[snd("thornmau-release", "cast"), snd("tiedown0-impact", "impact")]),
    "spinxdru": dict(icon="whirlwind", animation="spinningAttack", visuals=[vis("ring", "cast", FANG, on="caster", scale=1.0, opacity=0.5), slash(FANG, 0.5)], sounds=[snd("slash", "cast"), snd("thornmau-impact", "impact")]),
    "frenzdru": dict(icon="screaming", animation="shout", visuals=[vis("glow", "cast", FANG, on="caster", scale=0.8, opacity=0.4), vis("ring", "cast", FANG, on="caster", scale=0.8, opacity=0.5)], sounds=[snd("growl", "cast"), snd("bramblef-impact", "impact")]),
    "drinkdru": dict(icon="vampire-dracula", animation="drink", visuals=[motes(FANG, when="cast", on="caster", rate=20, radius=1.0, tex="dot", grav=-2), vis("glow", "cast", GOLD, on="caster", scale=0.5, opacity=0.3)], sounds=[snd("sapdrain-impact", "impact")]),
    "shakedru": dict(icon="knockout", animation="bigAttack", pause=0.12, shake=0.5, visuals=[vis("shockwave", "impact", FANG, scale=0.6), shards(FANG, 16, 1.0), vis("sparks", "impact", GOLD, scale=0.8, count=12)], sounds=[snd("thornmau-release", "cast"), snd("tiedown0-impact", "impact")]),
    "scentdru": dict(icon="bleeding-eye", animation="shout", visuals=[vis("flare", "impact", FANG, scale=0.6), motes(FANG, rate=10, radius=1.0, dur=1.0, tex="dot", grav=1)], sounds=[snd("growl", "cast"), snd("sic00000-impact", "impact")]),
    "packxdru": dict(icon="shadow-follower", animation="shout", pause=0.1, shake=0.3, visuals=[vis("shockwave", "cast", FANG, on="caster", scale=0.8), vis("smoke", "impact", ["#5a5a68", "#d8d8e8"], scale=1.0), motes(["#8890a8", "#e8ecff"], rate=24, radius=2.0, dur=1.0)], sounds=[snd("growl", "cast"), snd("callthor-impact", "impact")]),
    "redmndru": dict(icon="sun-radiations", animation="castOverhead", pause=0.15, shake=0.4, visuals=[vis("glow", "cast", MOON, on="caster", scale=1.2, opacity=0.45, duration=1), vis("ring", "cast", MOON, on="caster", scale=1.4, opacity=0.5), motes(MOON, when="cast", on="caster", rate=30, radius=2.0, dur=1.2)], sounds=[snd("growl", "cast"), snd("savagebl-impact", "impact", 0.07)]),
    "wolfdru": dict(icon="wolverine-claws", animation="transform", visuals=[vis("smoke", "cast", ["#5a4a3a", "#d8c8a8"], on="caster", scale=1.0), motes(FANG, when="cast", on="caster", rate=20, radius=1.2)], sounds=[snd("growl", "cast"), snd("callthor-impact", "impact")]),
    "packrdru": dict(icon="run", animation="shout", visuals=[vis("shockwave", "cast", FANG, on="caster", scale=0.9), vis("ring", "impact", GOLD, on="target", scale=0.6, opacity=0.4)], sounds=[snd("tailwind-release", "cast"), snd("tailwind-impact", "impact")]),
    "sprindru": dict(icon="sprint", animation="none", visuals=[vis("ribbon", "cast", FANG, on="caster", length=0.6, width=0.5), motes(GOLD, when="cast", on="caster", rate=10, radius=0.8, dur=0.5, tex="dot", grav=0)], sounds=[snd("thickets-release", "cast")]),
    # Shared
    "briarxdr": dict(icon="thorny-vine", animation="cast", visuals=[glow(BARK, 0.4), vis("bolt", "flight", BARK, scale=0.5), shards(BARK, 8, 0.5)], sounds=[snd("naturebo-windup", "cast"), snd("naturebo-release", "launch"), snd("naturebo-impact", "impact")]),
    "nettlxdr": dict(icon="curled-leaf", animation="cast", visuals=[vis("swirl", "cast", GREEN, on="caster", scale=0.4), motes(GREEN, rate=12, radius=0.9, dur=0.6, tex="dot", grav=0.5)], sounds=[snd("nettle00-release", "cast"), snd("nettle00-impact", "impact")]),
    "brambldr": dict(icon="high-grass", animation="castGround", visuals=[vis("decal", "impact", BARK, on="target", radius=8, duration=8, spin=0.1, opacity=0.4), shards(BARK, 18, 1.0, direction="up")], sounds=[snd("snarefie-impact", "cast"), snd("overgrow-impact", "impact")]),
    "menddrux": dict(icon="healing", animation="castOnAlly", visuals=[vis("glow", "cast", GREEN, on="caster", scale=0.4, opacity=0.35, duration=0.5), motes(GREEN)], sounds=[snd("mend0000-release", "cast"), snd("mend0000-impact", "impact")]),
    "rootsdru": dict(icon="plant-roots", animation="castGround", visuals=[glow(BARK, 0.4), shards(BARK, 9, 0.6, direction="up")], sounds=[snd("root0000-windup", "cast"), snd("root0000-impact", "impact")]),
    "natbldru": dict(icon="clover", animation="pray", visuals=[vis("ring", "cast", GREEN, on="caster", scale=1.2, opacity=0.4), motes(GOLD, on="target", rate=14, radius=1.0, dur=0.8)], sounds=[snd("grovewar-impact", "impact")]),
    "stagfdru": dict(icon="wingfoot", animation="transform", visuals=[vis("smoke", "cast", GREEN, on="caster", scale=0.9), motes(GOLD, when="cast", on="caster", rate=16, radius=1.2)], sounds=[snd("thickets-impact", "impact")]),
    "turtldru": dict(icon="rosa-shield", animation="transform", visuals=[vis("shield", "cast", BARK, on="caster", opacity=0.45, duration=0.8), vis("smoke", "cast", BARK, on="caster", scale=0.8)], sounds=[snd("barkskin-impact", "impact")]),
    "clnsedru": dict(icon="medicines", animation="castOnAlly", visuals=[motes(GREEN, rate=16, radius=1.0, dur=0.6, tex="dot", grav=-2), vis("ring", "impact", GREEN, on="target", scale=0.5, opacity=0.4)], sounds=[snd("cleanse0-impact", "impact")]),
    "startdru": dict(icon="silenced", animation="shout", visuals=[vis("flare", "impact", GREEN, scale=0.5), shards(BARK, 6, 0.4)], sounds=[snd("snapvine-release", "cast"), snd("snapvine-impact", "impact")]),
    "pacifdru": dict(icon="sleepy", animation="cast", visuals=[glow(GREEN, 0.4), motes(GREEN, rate=10, radius=1.0, dur=1.0)], sounds=[snd("charm000-windup", "cast"), snd("charm000-impact", "impact")]),
    "otterdru": dict(icon="wave-crest", animation="transform", visuals=[vis("ring", "cast", WATER, on="caster", scale=0.8, opacity=0.4, texture="ripple"), motes(WATER, when="cast", on="caster", rate=16, radius=1.0, tex="dot")], sounds=[snd("ripple00-impact", "impact")]),
    # Life
    "dmenddru": dict(icon="heart-plus", animation="castBig", visuals=[glow(GREEN, 0.6), vis("ring", "impact", GREEN, on="target", scale=0.8, opacity=0.5, texture="ripple"), motes(GREEN, rate=24, radius=1.4, dur=0.9)], sounds=[snd("swell000-windup", "cast"), snd("swell000-release", "launch"), snd("swell000-impact", "impact")]),
    "barksdru": dict(icon="healing-shield", animation="castOnAlly", visuals=[vis("shield", "impact", BARK, on="target", opacity=0.4, duration=0.8), shards(BARK, 6, 0.4)], sounds=[snd("stillwat-impact", "impact")]),
    "revivdru": dict(icon="spiral-bloom", animation="pray", visuals=[glow(GOLD, 0.6), motes(GOLD, rate=24, radius=1.4, dur=1.2)], sounds=[snd("waken000-windup", "cast"), snd("waken000-release", "launch"), snd("waken000-impact", "impact")]),
    "ggrowdru": dict(icon="regeneration", animation="castOnAlly", visuals=[vis("swirl", "cast", GREEN, on="caster", scale=0.4), motes(GREEN, rate=12, radius=1.0, dur=0.8)], sounds=[snd("dewfall0-release", "cast"), snd("dewfall0-impact", "impact")]),
    "harvsdru": dict(icon="wheat", animation="castOnAlly", visuals=[vis("burst", "impact", GOLD, scale=0.6), motes(GOLD, rate=24, radius=1.2, dur=0.6)], sounds=[snd("surge000-release", "cast"), snd("surge000-impact", "impact")]),
    "landwdru": dict(icon="oak", animation="castOverhead", pause=0.1, shake=0.3, visuals=[vis("shockwave", "cast", BARK, on="caster", scale=1.0), vis("ring", "impact", GREEN, on="target", scale=0.8, opacity=0.5), motes(GOLD, rate=20, radius=1.4, dur=1.0)], sounds=[snd("cloudbu1-release", "cast"), snd("cloudbu1-impact", "impact")]),
    "quickdru": dict(icon="hourglass", animation="castSelf", visuals=[vis("swirl", "cast", GOLD, on="caster", scale=0.6), vis("glow", "cast", GREEN, on="caster", scale=0.5, opacity=0.3)], sounds=[snd("ripple00-impact", "impact")]),
    "srainddr": dict(icon="holy-water", animation="castOverhead", visuals=[motes(WATER, when="cast", on="caster", rate=40, radius=3.0, dur=1.2, tex="dot", grav=2), vis("ring", "impact", GREEN, on="target", scale=0.6, opacity=0.4)], sounds=[snd("monsoon0-release", "cast"), snd("monsoon0-impact", "impact")]),
    "fleafdru": dict(icon="falling-leaf", animation="castBig", visuals=[glow(GREEN, 0.5), motes(GOLD, rate=20, radius=1.4, dur=1.0, grav=1), vis("ring", "impact", GREEN, on="target", scale=0.5, opacity=0.4)], sounds=[snd("deluge00-release", "cast"), snd("deluge00-impact", "impact")]),
    "galexdru": dict(icon="wind-slap", animation="shout", visuals=[vis("shockwave", "cast", GREEN, on="caster", scale=0.8), vis("swirl", "cast", GREEN, on="caster", scale=0.6)], sounds=[snd("gust0000-release", "cast"), snd("gust0000-impact", "impact")]),
    "hoakxdru": dict(icon="oak-leaf", animation="castOnAlly", visuals=[vis("shield", "impact", BARK, on="target", opacity=0.5, duration=1.0), vis("glow", "impact", GOLD, on="target", scale=0.6, opacity=0.3)], sounds=[snd("heartwoo-impact", "impact")]),
    "ogrowdru": dict(icon="flowers", animation="castGround", pause=0.1, visuals=[vis("decal", "impact", GREEN, on="ground", radius=30, duration=15, spin=0.05, opacity=0.35), shards(BARK, 20, 1.4, direction="up"), motes(GOLD, on="ground", rate=30, radius=3.0, dur=1.5)], sounds=[snd("grove000-impact", "impact")]),
    "egreedru": dict(icon="leaf-swirl", animation="castSelf", visuals=[vis("glow", "cast", GREEN, on="caster", scale=1.0, opacity=0.4, duration=1), vis("swirl", "cast", BARK, on="caster", scale=0.9)], sounds=[snd("mistrisi-impact", "impact")]),
}

DESC = {
    "scratdru": "A quick rake of claws. Builds a point.",
    "tearxdru": "Tears a wound that bleeds over 9 s and slows the enemy. Builds a point.",
    "bitexdru": "Finisher: a bite that hits harder for each point, and harder still on a bleeding enemy.",
    "lungedru": "Leap at an enemy. From stealth it builds 3 points and hits hard.",
    "bleeddru": "Finisher: a deep bleed on the enemy and up to 2 beside it, lasting 6 s for each point.",
    "spinxdru": "Rakes every enemy within 10 ft of you. Builds a point.",
    "frenzdru": "For 30 s your energy comes back much faster and Scratch hits much harder.",
    "drinkdru": "Restores 15 energy at once.",
    "shakedru": "Finisher: shakes the enemy, stunning it 1 s for each point.",
    "scentdru": "For 10 s your bleeds on the enemy hurt three times as much.",
    "packxdru": "Two spirit wolves savage your target for 40 s.",
    "redmndru": "For 15 s your finishers hit three times as hard, Bite also hits enemies near your target, and Bleed Out spreads to more of them.",
    "wolfdru": "You take the shape of a wolf. Scratch and Tear take the places of Briar Bolt and Nettle.",
    "packrdru": "You and allies within 90 ft run 60% faster and take 20% less magic damage for 8 s.",
    "sprindru": "Run 60% faster for 8 s.",
    "briarxdr": "A bolt of thorns at an enemy.",
    "nettlxdr": "Stinging nettles hurt an enemy over 12 s.",
    "brambldr": "Brambles burst up around your target, slowing and hurting it and up to 4 near it for 8 s.",
    "menddrux": "A quick heal on you or an ally.",
    "rootsdru": "Roots hold an enemy in place for 20 s. Damage frees it.",
    "natbldru": "You and allies within 120 ft deal 2% more damage and take 2% less for an hour.",
    "stagfdru": "You take the shape of a stag and run 40% faster. Out of combat only, and damage ends it.",
    "turtldru": "You take the shape of a turtle and take 60% less damage for 6 s.",
    "clnsedru": "Removes a poison and a disease from you or an ally.",
    "startdru": "Startles an enemy out of its spell, locking that school for 3 s.",
    "pacifdru": "Lulls a beast, humanoid, elemental or giant for 40 s. Damage wakes it. Only out of combat.",
    "otterdru": "You take the shape of an otter: you swim 50% faster and breathe under water.",
    "dmenddru": "Your main heal: big and slow.",
    "barksdru": "Bark wraps an ally, soaking up damage for 15 s.",
    "revivdru": "Brings a fallen ally back with 35% of their health. Only out of combat.",
    "ggrowdru": "Heals an ally over 15 s: slowly while they're near full health, and up to three times as fast when they're badly hurt.",
    "harvsdru": "Uses up your Green Growth on an ally to heal them at once.",
    "landwdru": "For 15 s you and allies within 90 ft have 30% more health and take 10% less damage, and each gets Green Growth.",
    "quickdru": "Your next heal within 15 s is instant.",
    "srainddr": "Rain heals you and allies within 90 ft over 10 s.",
    "fleafdru": "Leaves fall on the three most hurt allies near your target, healing each.",
    "galexdru": "A gale knocks back every enemy in front of you.",
    "hoakxdru": "An ally takes a third less damage for 8 s.",
    "ogrowdru": "A tree grows on a spot for 15 s, healing allies near it each second.",
    "egreedru": "For 20 s your direct heals also leave a shield of 40% of what they heal.",
}

NOTES = {
    "brambldr": "Stand-in for a patch of ground: a status on up to 5 enemies around the target, as the sims tuned it. Wants softCap past 5 (area-damage rule, format gap 2).",
    "spinxdru": "Area hits past 5 should shrink by the square root of 5 over the count; the engine shrinks by cap over count (format gap 2). No softCap yet, as the sims tuned it.",
    "packxdru": "Stand-in: a damage-over-time status on the target in place of two spirit wolf summons, as the sims tuned it. Lead Wolf and Hunt as One read this status.",
    "redmndru": "Bite spills to 4 more near the target, and Bleed Out spreads to 4 more, as tuned. Wants softCap past 5 (format gap 2).",
    "scentdru": "Stand-in: bleeds do three times the damage on the enemy rather than ticking faster (format approximations, Blood Scent).",
    "wolfdru": "Wolf Form shows a wolf body; the plan's humanoid wolf has no body yet. Scratch and Tear take the caster spells' places with replaces, so Fang loses Briar Bolt and Nettle on its bar even out of the form, and Fang's strikes don't require the form yet, so bots and the sims work without shifting.",
    "lungedru": "Its level curve carries the sims' quest-pace tuning, which is why it jumps between levels.",
    "packrdru": "Magic resistance as less damage taken from the non-physical schools (format approximations, Pack Run). Numbers are a draft, untuned.",
    "sprindru": "Numbers are a draft, untuned.",
    "shakedru": "Numbers are a draft, untuned.",
    "turtldru": "Numbers are a draft, untuned.",
    "stagfdru": "Out of combat only: requires not in combat, and damage or acting ends it rather than combat starting (format approximations, Stag Form).",
    "otterdru": "No otter body yet, so the form doesn't change your look.",
    "ggrowdru": "Stand-in (format gap 1): three periodic heals banded by the holder's health, a fifth above 75%, normal from 35 to 75%, three times under 35%. It doesn't hold a fixed pool, so it can heal more in all than written. " + HEAL_NOTE,
    "landwdru": "+30% max health plus a heal of 30%, so current health rises too (format approximations, Land's Wrath).",
    "ogrowdru": "Stand-in: a healing area on the ground rather than a summoned tree.",
    "menddrux": HEAL_NOTE, "dmenddru": HEAL_NOTE + " 30% of a tank before 20, by its level curve.", "barksdru": HEAL_NOTE,
    "srainddr": HEAL_NOTE, "fleafdru": HEAL_NOTE,
    "harvsdru": "Stand-in: a fixed heal of 15% of a tank, about half a fresh Green Growth, then Green Growth ends. Paying out what Green Growth had left needs a consume with dealsLeft, which today skips the level curves and Green Growth's health bands, so it heals far too little past 20 and pays all three bands at once. " + HEAL_NOTE,
    "briarxdr": "Life's damage spells use attack power, as the sims tuned them; the class has agility and intellect both as primary stats.",
}

# ---------- new abilities ----------
M = lambda n: [{"resource": "mana", "percent": n}]
E = lambda n: [{"resource": "energy", "amount": n}]


def ab(id, name, level, target, effects, **k):
    a = {"id": id, "name": name, "level": level, "target": target, "effects": effects}
    a.update(k)
    return a


def st(s, to="target", **k):
    return {"type": "status", "affects": to, "status": s, **k}


def heal(amount, to="target", **k):
    return {"type": "heal", "affects": to, "amount": amount, **k}


ALLIES = dict(radius=90)
NEW = [
    # shared
    ab("menddrux", "Mend", 1, "ally", [heal(tank(0.2))], range=120, school="nature", cost=M(11), cooldown=6, levelCurve=HEAL_CURVE, tags=["spell", "heal", "directHeal"]),
    ab("rootsdru", "Roots", 4, "enemy", [st("srootsdr")], range=90, school="nature", castTime=1.5, cost=M(6), tags=["spell", "control"]),
    ab("natbldru", "Nature's Blessing", 4, "self", [st("snatbldr", "allies", radius=120)], cost=M(5), requires=[{"inCombat": False}], tags=["spell", "buff"]),
    ab("stagfdru", "Stag Form", 6, "self", [st("sstagfdr", "self")], requires=[{"inCombat": False}], tags=["form"]),
    ab("turtldru", "Turtle Form", 8, "self", [st("sturtldr", "self")], cooldown=90, gcd=0, tags=["form", "defensive"]),
    ab("clnsedru", "Cleanse", 12, "ally", [{"type": "dispel", "affects": "target", "dispels": ["poison", "disease"], "count": 2}], range=120, school="nature", cost=M(6), cooldown=8, tags=["spell"]),
    ab("startdru", "Startle", 14, "enemy", [{"type": "interrupt", "affects": "target", "lockout": 3}], range=30, school="nature", cooldown=15, gcd=0, tags=["interrupt"]),
    ab("pacifdru", "Pacify", 18, "enemy", [st("spacifdr")], range=90, school="nature", castTime=1.5, cost=M(6), creatureTypes=["beast", "humanoid", "elemental", "giant"], requires=[{"inCombat": False}], tags=["spell", "control"]),
    ab("otterdru", "Otter Form", 46, "self", [st("sotterdr", "self")], tags=["form"]),
    # Fang
    ab("wolfdru", "Wolf Form", 10, "self", [st("swolfdr", "self")], tags=["form"]),
    ab("packrdru", "Pack Run", 20, "self", [st("spackrdr", "allies", **ALLIES)], cooldown=120, gcd=0, tags=["cooldown", "group"]),
    ab("sprindru", "Sprint", 22, "self", [st("ssprindr", "self")], cooldown=60, gcd=0, tags=["movement"]),
    ab("shakedru", "Shake", 30, "enemy", [st("sshakedr", duration=0, durationPerSpent=1)], range="melee", school="physical", cost=[{"resource": "points", "amount": 1, "all": True}, {"resource": "energy", "amount": 25}], cooldown=20, tags=["strike", "finisher", "control"]),
    # Life
    ab("dmenddru", "Deep Mend", 10, "ally", [heal(tank(0.4))], range=120, school="nature", castTime=3, cost=M(17), levelCurve=DEEP_CURVE, tags=["spell", "heal", "directHeal"]),
    ab("barksdru", "Bark Shield", 10, "ally", [st("sbarksdr")], range=120, school="nature", cost=M(9), cooldown=6, levelCurve=HEAL_CURVE, tags=["spell", "heal"]),
    ab("revivdru", "Revive", 10, "ally", [{"type": "resurrect", "affects": "target", "health": 35}], range=120, school="nature", castTime=8, cost=M(20), requires=[{"inCombat": False}], tags=["spell"]),
    ab("ggrowdru", "Green Growth", 16, "ally", [st("sggrowdr")], range=120, school="nature", cost=M(6), levelCurve=HEAL_CURVE, tags=["spell", "heal", "hot"]),
    ab("harvsdru", "Harvest", 20, "ally", [heal(tank(0.15)), {"type": "consume", "affects": "target", "status": "sggrowdr"}], range=120, school="nature", cost=M(5), cooldown=10, requires=[{"status": "sggrowdr", "on": "target"}], levelCurve=HEAL_CURVE, tags=["spell", "heal", "directHeal"]),
    ab("landwdru", "Land's Wrath", 20, "self", [st("slandwdr", "allies", **ALLIES), heal({"maxHealth": 0.3}, "allies", **ALLIES), st("sggrowdr", "allies", **ALLIES)], cooldown=180, gcd=0, levelCurve=HEAL_CURVE, tags=["cooldown", "group", "heal"]),
    ab("quickdru", "Quicken", 24, "self", [st("squickdr", "self")], cooldown=30, gcd=0, tags=["cooldown"]),
    ab("srainddr", "Spring Rain", 26, "self", [st("ssraindr", "allies", **ALLIES)], school="nature", cost=M(10), cooldown=30, levelCurve=HEAL_CURVE, tags=["spell", "heal", "hot"]),
    ab("fleafdru", "Falling Leaves", 30, "ally", [heal(tank(0.2), "allies", around="target", radius=40, max=3, prefers="lowestHealth")], range=120, school="nature", castTime=2, cost=M(20), levelCurve=HEAL_CURVE, tags=["spell", "heal", "directHeal"]),
    ab("galexdru", "Gale", 36, "self", [{"type": "move", "affects": "enemies", "radius": 30, "cone": 90, "kind": "knockback", "distance": 25, "height": 5}], school="nature", cost=M(4), cooldown=30, tags=["spell", "control"]),
    ab("hoakxdru", "Heart of Oak", 40, "ally", [st("shoakxdr")], range=120, cooldown=120, gcd=0, tags=["cooldown", "defensive"]),
    ab("ogrowdru", "Old Growth", 50, "ally", [{"type": "effectArea", "affects": "allies", "around": "target", "radius": 30, "lasts": 15, "every": 1, "effect": heal(tank(0.04), "self")}], range=120, school="nature", cost=M(10), cooldown=120, levelCurve=HEAL_CURVE, tags=["spell", "heal", "cooldown"]),
    ab("egreedru", "Evergreen", 60, "self", [st("severgdr", "self")], cooldown=180, gcd=0, tags=["cooldown"]),
]

DIRECT = ["menddrux", "dmenddru", "harvsdru", "fleafdru"]


def buff(id, name, effects, duration=None, kind="buff", **k):
    s = {"id": id, "name": name, "kind": kind, "effects": effects}
    if duration is not None:
        s["duration"] = duration
    s.update(k)
    return s


def hidden(id, name, effects, **k):
    return {"id": id, "name": name, "kind": "hidden", "effects": effects, **k}


def mod(ids, change=None, **k):
    e = {"type": "modify", "abilities": ids}
    if change:
        e["change"] = change
    e.update(k)
    return e


def trig(on, effect, **k):
    return {"type": "trigger", "on": on, "effect": effect, **k}


GG_TICK = 0.06
NEWS = [
    buff("srootsdr", "Rooted", [{"type": "control", "control": "root"}], 20, "debuff", dispel="magic", breaksOn=["damage"], icon="plant-roots", description="Held in place by roots. Damage frees it.",
         aura={"effect": "decal", "colors": BARK, "radius": 3, "opacity": 0.5, "duration": "status"}),
    buff("snatbldr", "Nature's Blessing", [{"type": "stat", "stat": "damageDone", "multiply": 1.02}, {"type": "stat", "stat": "damageTaken", "multiply": 0.98}], 3600, icon="clover", description="2% more damage done, 2% less taken."),
    buff("sstagfdr", "Stag Form", [{"type": "transform", "into": "ustagdru"}, {"type": "stat", "stat": "movementSpeed", "multiply": 1.4}], None, group="form", breaksOn=["damage", "action"], icon="wingfoot", description="Running 40% faster as a stag."),
    buff("sturtldr", "Turtle Form", [{"type": "transform", "into": "uturtdru"}, {"type": "stat", "stat": "damageTaken", "multiply": 0.4}], 6, icon="rosa-shield", description="Taking 60% less damage.",
         aura={"effect": "shield", "colors": BARK, "opacity": 0.25, "duration": "status"}),
    buff("spacifdr", "Pacified", [{"type": "control", "control": "incapacitate"}], 40, "debuff", dispel="magic", limit=1, breaksOn=["damage"], icon="sleepy", description="Lulled: doing nothing. Damage wakes it.",
         aura={"effect": "motes", "colors": GREEN, "rate": 3, "radius": 1, "duration": "status", "opacity": 0.4}),
    buff("sotterdr", "Otter Form", [{"type": "stat", "stat": "swimSpeed", "multiply": 1.5}, {"type": "waterBreathing"}], None, group="form", icon="wave-crest", description="Swimming 50% faster, breathing under water."),
    buff("swolfdr", "Wolf Form", [{"type": "transform", "into": "uwolfdru"}], None, group="form", icon="wolverine-claws", description="In the shape of a wolf."),
    buff("spackrdr", "Pack Run", [{"type": "stat", "stat": "movementSpeed", "multiply": 1.6}, {"type": "stat", "stat": "damageTaken", "multiply": 0.8, "schools": ["holy", "fire", "nature", "frost", "shadow", "arcane"]}], 8, icon="run", description="Running 60% faster and taking 20% less magic damage."),
    buff("ssprindr", "Sprint", [{"type": "stat", "stat": "movementSpeed", "multiply": 1.6}], 8, icon="sprint", description="Running 60% faster."),
    buff("sshakedr", "Shaken", [{"type": "control", "control": "stun"}], 0, "debuff", icon="knockout", description="Stunned."),
    buff("sbarksdr", "Bark Shield", [{"type": "absorb", "amount": tank(0.25)}], 15, icon="healing-shield", description="Soaking up damage.",
         aura={"effect": "shield", "colors": BARK, "opacity": 0.25, "duration": "status"}),
    buff("sggrowdr", "Green Growth", [
        {"type": "periodic", "every": 3, "does": "heal", "amount": tank(GG_TICK * 0.2), "when": [{"health": "self", "above": 75}]},
        {"type": "periodic", "every": 3, "does": "heal", "amount": tank(GG_TICK), "when": [{"health": "self", "above": 35}, {"health": "self", "below": 75}]},
        {"type": "periodic", "every": 3, "does": "heal", "amount": tank(GG_TICK * 3), "when": [{"health": "self", "below": 35}]}],
        15, stacking="refresh", dispel="magic", icon="regeneration", description="Healing over time, faster the more hurt you are.",
        aura={"effect": "motes", "colors": GREEN, "rate": 4, "radius": 0.8, "gravity": -0.5, "duration": "status", "opacity": 0.4},
        notes="Format gap 1 stand-in: see Green Growth's notes."),
    buff("slandwdr", "Land's Wrath", [{"type": "stat", "stat": "maxHealth", "multiply": 1.3}, {"type": "stat", "stat": "damageTaken", "multiply": 0.9}], 15, icon="oak", description="30% more health and 10% less damage taken.",
         aura={"effect": "glow", "colors": BARK, "opacity": 0.25, "duration": "status"}),
    buff("squickdr", "Quicken", [mod(DIRECT, "castTime", set=0)], 15, icon="hourglass", consumedBy={"abilities": DIRECT}, description="Your next heal is instant."),
    buff("ssraindr", "Spring Rain", [{"type": "periodic", "every": 2, "does": "heal", "amount": tank(0.08)}], 10, icon="holy-water", description="Healing over time.",
         aura={"effect": "motes", "colors": WATER, "rate": 5, "radius": 1.0, "gravity": 2, "duration": "status", "opacity": 0.4}),
    buff("shoakxdr", "Heart of Oak", [{"type": "stat", "stat": "damageTaken", "multiply": 0.65}], 8, icon="oak-leaf", description="Taking a third less damage.",
         aura={"effect": "shield", "colors": BARK, "opacity": 0.3, "duration": "status"}),
    buff("severgdr", "Evergreen", [trig("heal", st("seversdr", "hit", amount={"shareOfTrigger": 0.4}), abilities=DIRECT)], 20, icon="leaf-swirl", description="Your direct heals also leave a shield."),
    buff("seversdr", "Evergreen Shield", [{"type": "absorb", "amount": {"shareOfTrigger": 1}}], 10, icon="leaf-swirl", description="Soaking up damage.",
         notes="Its size is set by the heal that applied it, 80% of what Evergreen's heal did."),
    hidden("sbarkhdr", "Bark Heals", [mod(DIRECT, "healing", multiply=1.2, when=[{"status": "sbarksdr", "on": "target"}])], description="Your direct heals are 20% bigger on anyone with your Bark Shield."),
]

UNITS = [
    {"id": "uwolfdru", "name": "Wolf", "description": "Your wolf shape.", "creatureType": "beast", "look": {"body": "wolf", "coloration": "brown"}, "notes": "Only a look for Wolf Form. The plan's humanoid wolf has no body yet."},
    {"id": "ustagdru", "name": "Stag", "description": "Your stag shape.", "creatureType": "beast", "look": {"body": "stag"}, "notes": "Only a look for Stag Form."},
    {"id": "uturtdru", "name": "Turtle", "description": "Your turtle shape.", "creatureType": "beast", "look": {"body": "turtle"}, "notes": "Only a look for Turtle Form."},
]

# ---------- talents ----------
FANG_T = {  # extra effects for the generator's placeholder talents, by status id
    "tfedxxdr": [mod(["bitexdru"], addEffects=[heal({"perSpent": {"maxHealth": 0.02}}, "self")])],
    "tshelldr": [{"type": "modify", "statuses": ["sturtldr"], "statusEffects": [{"type": "periodic", "every": 1, "does": "heal", "amount": {"maxHealth": 0.04}}]}],
    "tbmealdr": [trig("dealDamage", heal({"shareOfTrigger": 0.15}, "self"), categories=["bleed"])],
}
NEW_TALENT_S = [
    hidden("teagerdr", "Eager Hunter", [trig("crit", {"type": "cooldown", "affects": "self", "abilities": ["lungedru"], "by": 1})]),
    hidden("tbtraidr", "Blood Trail", [trig("spend", {"type": "cooldown", "affects": "self", "abilities": ["sprindru"], "by": 2}, resource="points", every=1)]),
    hidden("tsleekdr", "Sleek Pelt", [mod(["lungedru", "sprindru"], addEffects=[{"type": "dispel", "affects": "self", "dispels": ["root", "slow"], "count": 2}])]),
    # Life
    hidden("trsapdr", "Rising Sap", [trig("cast", st("srsapdr", "self"), abilities=["menddrux"], chance=0.25)]),
    buff("srsapdr", "Rising Sap", [mod(["dmenddru"], "cost", resource="mana", multiply=0.6)], 15, icon="vine-flower", consumedBy={"abilities": ["dmenddru"]}, description="Your next Deep Mend costs 40% less."),
    hidden("tfbarkdr", "Full Bark", [trig("overheal", st("sbarksdr", "hit"), abilities=["dmenddru"])],
           notes="Stand-in: any overheal from Deep Mend gives a full Bark Shield rather than one the size of the overheal."),
    hidden("tsapwddr", "Sapwood", [mod(["menddrux"], addEffects=[st("ssapwddr")])],
           notes="The plan takes the Bark Shield button away; a talent can't yet (format gap 4), so the button stays."),
    buff("ssapwddr", "Sapwood", [{"type": "absorb", "amount": tank(0.02)}], 15, icon="healing-shield", description="Soaking up a little damage."),
    hidden("tcpourdr", "Clean Pour", [mod(["dmenddru"], "cost", resource="mana", multiply=0.9), trig("overheal", {"type": "resource", "affects": "self", "resource": "mana", "amount": {"shareOf": {"of": "maxResource", "resource": "mana", "share": 0.04}}}, abilities=["dmenddru"], cooldown=1)],
           notes="Stand-in: an overheal gives back a flat 4% of your mana, about half of Deep Mend's cost, not mana by what it healed past full. Full Bark's shield should not count as past full."),
    hidden("tttithdr", "Thorn Tithe", [mod(["briarxdr"], addEffects=[{"type": "resource", "affects": "self", "resource": "mana", "amount": {"shareOf": {"of": "maxResource", "resource": "mana", "share": 0.03}}}])]),
    hidden("tdwelldr", "Deep Well", [{"type": "periodic", "every": 5, "does": "resource", "resource": "mana", "amount": {"shareOf": {"of": "maxResource", "resource": "mana", "share": 0.004}}}]),
    hidden("tstridr", "Stride", [trig("cast", st("sstridr", "self"), abilities=["menddrux"])]),
    buff("sstridr", "Stride", [mod(["dmenddru"], overrides={"castWhileMoving": True})], 10, icon="footprint", consumedBy={"abilities": ["dmenddru"]}, description="You can cast Deep Mend while moving."),
    hidden("tfwinddr", "Fair Wind", [{"type": "stat", "stat": "movementSpeed", "add": 10, "perCount": {"holders": "sggrowdr", "max": 3}}],
           notes="Counts allies with your Green Growth only, not Spring Rain."),
    hidden("tsheardr", "Stag's Heart", [mod(["stagfdru"], ignores=["requires"]), {"type": "modify", "statuses": ["sstagfdr"], "overrides": {"breaksOn": ["action"]}}]),
    hidden("tlharvdr", "Late Harvest", [mod(["harvsdru"], "healing", multiply=1.5)],
           notes="Stand-in: a flat 50% more, not 8% more for each second Green Growth has been on, up to double."),
    hidden("tseedfdr", "Seedfall", [mod(["harvsdru"], addEffects=[heal(tank(0.15), "allies", around="target", radius=40, max=2, prefers="lowestHealth", exceptTarget=True)])],
           notes="Stand-in: heals the two most hurt others a fixed 15% of a tank, not as much again as the Harvest."),
    hidden("twfalldr", "Windfall", [{"type": "modify", "statuses": ["sggrowdr"], "statusEffects": [trig("healthBelow", {"type": "heal", "affects": "holder", "amount": tank(0.075)}, threshold=50), trig("healthBelow", {"type": "consume", "affects": "holder", "status": "sggrowdr"}, threshold=50)]}],
           notes="Stand-in: a fixed heal of 7.5% of a tank, half of Harvest's, then Green Growth ends (see Harvest's notes). The plan takes the Harvest button away; a talent can't yet (format gap 4), so the button stays."),
    hidden("tsteaddr", "Steady Hands", [trig("cast", st("ssteaddr", "self"), abilities=["dmenddru"])]),
    buff("ssteaddr", "Steady Hands", [mod(["dmenddru"], "castTime", add=-0.3, perCount={"statusStacks": "ssteaddr", "max": 4})], 10, icon="meditation", stacking="stack", maxStacks=4, breaksOn=["action"], keptBy={"abilities": ["dmenddru"]}, description="Deep Mend casts faster."),
    hidden("tqseasdr", "Quick Season", [trig("cast", {"type": "cooldown", "affects": "self", "abilities": ["quickdru"], "by": 5}, abilities=["harvsdru"])],
           notes="Only Harvests by hand count; Windfall's don't yet."),
    hidden("tdpourdr", "Downpour", [mod(["srainddr"], addEffects=[heal(tank(0.06), "allies", radius=90)]), {"type": "modify", "statuses": ["ssraindr"], "change": "healing", "multiply": 0.85}]),
]
LIFE_TIERS = {
    "15": [("trsapdr", "Rising Sap", "Each Mend has a 25% chance to make your next Deep Mend cost 40% less."),
           ("tfbarkdr", "Full Bark", "What Deep Mend heals past full health goes into a Bark Shield."),
           ("tsapwddr", "Sapwood", "Mend also leaves a small shield.")],
    "25": [("tcpourdr", "Clean Pour", "Deep Mend costs 10% less, and healing past full gives back some of its mana."),
           ("tttithdr", "Thorn Tithe", "Briar Bolt gives back 3% of your mana."),
           ("tdwelldr", "Deep Well", "You get back a little of your mana every few seconds.")],
    "35": [("tstridr", "Stride", "Mend lets you cast a Deep Mend while moving, within 10 s."),
           ("tfwinddr", "Fair Wind", "You move 10% faster for each ally with your Green Growth, up to 30%."),
           ("tsheardr", "Stag's Heart", "Stag Form can be used in a fight.")],
    "45": [("tlharvdr", "Late Harvest", "Harvest heals more."),
           ("tseedfdr", "Seedfall", "Harvest also heals the two most hurt allies near the one you use it on."),
           ("twfalldr", "Windfall", "Green Growth harvests itself, at half, when the ally falls under 50%.")],
    "55": [("tsteaddr", "Steady Hands", "Each Deep Mend in a row casts 0.3 s faster, up to 1.2 s."),
           ("tqseasdr", "Quick Season", "Each Harvest takes 5 s off Quicken's cooldown."),
           ("tdpourdr", "Downpour", "Spring Rain also heals the party a little right away, and a little less over time.")],
}
FANG_DESC = {
    "tdscradr": ("Double Scratch", "Scratch hits twice and builds two points, for a little more damage and energy."),
    "tfreshdr": ("Fresh Wound", "Tear builds two extra points on an enemy that isn't bleeding yet."),
    "trelydru": ("Reliability", "Scratch renews Tear on the target."),
    "tfedxxdr": ("Fed", "Bite heals you 2% of your health for each point."),
    "tshelldr": ("Deep Shell", "Turtle Form also heals you 4% of your health a second."),
    "tbmealdr": ("Blood Meal", "You heal a little whenever your bleeds hurt something."),
    "twidewdr": ("Wide Wounds", "Tear also bleeds one more enemy beside the target."),
    "tripwddr": ("Rip Wide", "Bite makes Bleed Out on the target last longer, more for each point."),
    "towndru": ("One Wound", "Bite leaves a weaker Bleed Out by itself."),
    "tleadwdr": ("Lead Wolf", "A finisher while the pack hunts your target makes the wolves bite at once."),
    "tendfdr": ("Endless Frenzy", "Each crit from an ability on its target makes Frenzy last 15 s longer, at most once every 1.5 s, up to a limit. Auto-attacks and bleeds don't count."),
    "thuntdr": ("Hunt as One", "Call the Pack also starts Frenzy for 40 s, and your bleeds hurt the pack's prey more."),
    "teagerdr": ("Eager Hunter", "Each crit takes 1 s off Lunge's cooldown."),
    "tbtraidr": ("Blood Trail", "Each point a finisher spends takes 2 s off Sprint's cooldown."),
    "tsleekdr": ("Sleek Pelt", "Lunge and Sprint free you from roots and slows."),
}
FANG_TNOTES = {
    "towndru": "The plan takes the Bleed Out button away; a talent can't yet (format gap 4), so the button stays.",
    "thuntdr": "The plan takes the Frenzy button away; a talent can't yet (format gap 4), so the button stays. The bleed bonus is Claude's pitch, sized in the sims to land within 3 of its tier.",
    "tleadwdr": "Stand-in: a hit on the target while Call the Pack's status is on it, since the wolves aren't summons yet.",
    "tsleekdr": "Roots don't block abilities, so Lunge and Sprint already work while rooted; this adds the freeing.",
}

# ---------- assemble ----------
A = [a for a in C["abilities"] if SIM or a["id"] != "poolxdru"]
names = {"scratdru": "Scratch"}
for a in A:
    a["name"] = names.get(a["id"], a["name"])
A += NEW
for a in A:
    if a["id"] == "poolxdru":
        continue
    look = LOOK[a["id"]]
    a.update(look)
    a["description"] = DESC[a["id"]]
    if a["id"] in NOTES:
        a["notes"] = NOTES[a["id"]]
    a.setdefault("school", "nature" if "spell" in a.get("tags", []) else a.get("school", "physical"))
    if "school" in a and a["target"] == "self" and a["school"] == "physical" and "strike" not in a.get("tags", []):
        del a["school"]
by = {a["id"]: a for a in A}
by["scratdru"]["replaces"] = "briarxdr"
by["tearxdru"]["replaces"] = "nettlxdr"
by["brambldr"]["replaces"] = "nettlxdr"
by["brambldr"]["notes"] += " Replaces Nettle for Life from 10 (pitch, to keep Life at 7 buttons)."
by["frenzdru"]["notes"] = "Frenzy's multiplier reaches Scratch only, as tuned."
by["drinkdru"]["notes"] = "The plan has it restore mana too; the sims tuned energy only."

pas = {p["status"] for p in C["passives"]}
S = [s for s in C["statuses"] if s["id"] not in ("spool0dr", "spoolbdr") or s["id"] in pas]
SDESC = {
    "steardru": ("Bleeding and slowed.", "open-wound"), "sbleedru": ("Bleeding.", "dripping-blade"), "sfrenzdr": ("Energy comes back much faster and Scratch hits much harder.", "screaming"),
    "sscentdr": ("Bleeds hurt it three times as much.", "bleeding-eye"), "spackxdr": ("Hunted by spirit wolves.", "shadow-follower"), "sowndrux": ("Bleeding.", "dripping-blade"),
    "shuntbdr": ("Bleeds hurt it more.", "shadow-follower"), "snettldr": ("Stung by nettles.", "curled-leaf"), "sbrambdr": ("Caught in brambles: slowed and hurt.", "high-grass"),
    "sredmndr": ("Finishers hit harder and reach more enemies.", "sun-radiations"),
}
for s in S:
    if s["id"] in SDESC:
        s["description"], s["icon"] = SDESC[s["id"]]
    elif s.get("kind") == "hidden":
        s.pop("icon", None)
        s["description"] = s.get("description") if s.get("description") not in (None, s["name"]) else s["name"] + "."
    if s["id"] in FANG_T:
        s["effects"] = [e for e in s["effects"] if e.get("type") != "none"] + FANG_T[s["id"]]
    if s["id"] in FANG_DESC:
        s["name"], s["description"] = FANG_DESC[s["id"]]
    if s["id"] in FANG_TNOTES:
        s["notes"] = FANG_TNOTES[s["id"]]
sby = {s["id"]: s for s in S}
sby["sfrenzdr"]["name"] = "Frenzy"
sby["sscrardr"]["name"] = "Scratch, later ranks"
sby["sscrardr"]["description"] = "Scratch costs 40 energy, down from 50."
sby["spool1dr"]["description"] = "25 more energy."
sby["spool2dr"]["description"] = "25 more energy."
sby["scritpdr"]["description"] = "Crits with Scratch, Tear and Ripping Spin build an extra point."
MASTL = float(os.environ.get("DRU_MASTL", "1.5"))  # Life: heal share per mastery point, for each of your effects on the ally
sby["smastxdr"]["effects"] += [{"type": "stat", "stat": "healingDone", "mastery": MASTL, "when": [{"status": "slifexdr", "on": "self"}, {"status": s, "on": "target"}]} for s in ("sbarksdr", "sggrowdr")]
sby["smastxdr"]["effects"][0]["when"] = [{"status": "sfangxdr", "on": "self"}]
sby["smastxdr"]["name"] = "Wild Heart"
sby["smastxdr"]["notes"] = "Fang: bleeds do more damage, by mastery. Life: heals are stronger on an ally for each of Bark Shield and Green Growth on them, by mastery. One class-wide status, each part gated on its spec's status. The name is the user's (2026-12-19)."
sby["sbrambdr"]["notes"] = "Wants softCap past 5 (format gap 2)."
S += NEWS + NEW_TALENT_S
for s in NEW_TALENT_S:
    if s["kind"] == "hidden":
        s.setdefault("description", s["name"] + ".")

T = {}
for lvl, ts in C["talents"].items():
    T[lvl] = [{"id": t["id"], "name": FANG_DESC[t["id"]][0], "grants": [{"status": t["id"], "spec": "fang"}], "specializations": {"fang": FANG_DESC[t["id"]][1]}} for t in ts]
T["35"] = [{"id": i, "name": FANG_DESC[i][0], "grants": [{"status": i, "spec": "fang"}], "specializations": {"fang": FANG_DESC[i][1]}} for i in ("teagerdr", "tbtraidr", "tsleekdr")]
for lvl, ts in LIFE_TIERS.items():
    T.setdefault(lvl, [])
    T[lvl] += [{"id": i, "name": n, "grants": [{"status": i, "spec": "life"}], "specializations": {"life": d}} for i, n, d in ts]
T = {k: T[k] for k in sorted(T, key=int)}

fang_ids = [a for a in C["specializations"][0]["abilities"] if SIM or a != "poolxdru"] + ["wolfdru", "packrdru", "sprindru", "shakedru"]
life_ids = ["brambldr", "dmenddru", "barksdru", "revivdru", "ggrowdru", "harvsdru", "landwdru", "quickdru", "srainddr", "fleafdru", "galexdru", "hoakxdru", "ogrowdru", "egreedru"]
SP = [
    {"id": "fang", "name": "Fang", "role": "damage", "status": "sfangxdr", "description": "A wolf-shaped melee fighter: build points with claws, spend them on bites and bleeds.", "abilities": fang_ids},
    {"id": "life", "name": "Life", "role": "healer", "status": "slifexdr", "description": "A healer of shields, heals over time and big slow mends, who fights alone with a few nature spells.", "abilities": life_ids},
]
shared = [a["id"] for a in A if a["id"] not in fang_ids and a["id"] not in life_ids]
assert set(shared) == {"briarxdr", "nettlxdr", "menddrux", "rootsdru", "natbldru", "stagfdru", "turtldru", "clnsedru", "startdru", "pacifdru", "otterdru"}, shared

R = C["resources"]
R[0]["color"] = "#5a7fd8"

out = {
    "id": "druid", "name": "Druid",
    "description": "A shapeshifter of the wild. Fang fights as a wolf, building points with its claws and spending them on bites and bleeds. Life heals with bark shields, growth and mending.",
    "colors": {"major": "#3f7d4a", "minor": "#c8e0a0"},
    "primaryStats": ["agility", "intellect"],
    "resources": R,
    "armor": [{"type": "leather", "level": 1}],
    "weapons": ["staff", "mace", "dagger", "polearm"],
    "offhands": ["orb"],
    "startingGear": {"weapon": "staff", "offhand": "none"},
    "levelCurve": C["levelCurve"],
    "autoAttackCurve": C["autoAttackCurve"],
    "units": UNITS,
    "specializations": SP,
    "talents": T,
    "passives": C["passives"] + [{"status": "sbarkhdr", "level": 18}],
    "mastery": {"name": "Wild Heart", "description": "Fang's bleeds do more damage. Life's heals are stronger on an ally for each of your Bark Shield and Green Growth on them.", "status": "smastxdr"},
    "abilities": A,
    "statuses": S,
    "notes": "Draft Druid from plans/classes-simple-four-druid.md, 2026-12-19. Fang's and Life's damage numbers come from the sims (druid_final10, full run 2026-12-20, masteries 2026-12-20); Life's heals are measured in the engine (dru_hsize.py); Pack Run, Sprint, Shake, Turtle Form and the shared utility are untuned drafts. Stand-ins carry notes, keyed to plans/classes-simple-four-format-gaps.md. Names haven't been through check-ip.",
}


def strip_zero(x):
    if isinstance(x, dict):
        if x.get("duration") == 0:
            del x["duration"]
        for v in x.values():
            strip_zero(v)
    elif isinstance(x, list):
        for v in x:
            strip_zero(v)


strip_zero(out)  # a status applied with durationPerSpent and no duration lasts only what's spent
text = json.dumps(out, indent=1)
for a, b in [("wolfdru", "wolffdru"), ("swolfdr", "swolffdr"), ("towndru", "townwddr"), ("tendfdr", "tendfrdr"), ("thuntdr", "thuntodr"),
             ("trsapdr", "trsapsdr"), ("srsapdr", "srsapsdr"), ("tstridr", "tstrdddr"), ("sstridr", "sstrdddr")]:
    assert f'"{b}"' not in text, b
    text = text.replace(f'"{a}"', f'"{b}"')
os.makedirs(os.path.dirname(OUT), exist_ok=True)
open(OUT, "w").write(text)
SIM or print("wrote", OUT, len(A), "abilities", len(S), "statuses")

# ---------- softCap 6 stand-in for the 5-target rule (coordinator, 2026-12-19) ----------
d = json.loads(open(OUT).read())
ab_ = {a["id"]: a for a in d["abilities"]}
st_ = {s["id"]: s for s in d["statuses"]}
SC = " softCap 6 stands in for the rule that area hits past 5 shrink by the square root of 5 over the count (format gap 2); tuning ran packs of up to 4, so the tuned numbers hold."
ab_["spinxdru"]["effects"][0]["softCap"] = 6
ab_["spinxdru"]["notes"] = "Area damage:" + SC
ab_["brambldr"]["effects"][0]["softCap"] = 6
ab_["brambldr"]["notes"] = "Stand-in for a patch of ground: a status on up to 5 enemies around the target, as the sims tuned it." + SC + " With its 5-enemy limit the cap doesn't bite yet. Replaces Nettle for Life from 10 (pitch, to keep Life at 7 buttons)."
st_["sbrambdr"]["effects"][0]["softCap"] = 6
st_["sbrambdr"]["notes"] = "See Bramble Patch's notes."
rm = st_["sredmndr"]
rm["effects"][1]["overrides"]["extraTargets"].update({"max": 9, "softCap": 5})
rm["notes"] = "Bite spills to up to 9 more near the target, softCap 5 on the spill so 6 in all share it, and Bleed Out spreads to 4 more, a bleed on each." + SC
open(OUT, "w").write(json.dumps(d, indent=1))
SIM or print("softCap added")
