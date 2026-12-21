"""pal_build.py OUT: the stock Paladin class record for stock-system 0.3.0, from gen_pal.py at pal_final28.json's numbers,
with the rest of the plan's kit, the format-gap stand-ins, and stock looks and sounds borrowed from the old classes."""
import json, os, subprocess, sys, copy

HERE = os.path.dirname(os.path.abspath(__file__))
OLD = os.path.join(HERE, "..", "packages", "old-classes")
p = json.load(open(os.environ.get("PALPARAMS") or os.path.join(HERE, "pal_final28.json")))
p["extra"] = None; p["dextra"] = None
subprocess.run(["python3", "gen_pal.py", json.dumps(p)], check=True, cwd=HERE, env=dict(os.environ, PALDIR=os.environ.get("PALB", "pal_b")), stdout=subprocess.DEVNULL)
C = json.load(open(os.path.join(HERE, os.environ.get("PALB", "pal_b") + "/main/stock-system/records/classes/paladin.json")))

old = {}
for f in ["knight", "cleric", "monk", "druid"]:
    for a in json.load(open(os.path.join(OLD, f + ".json")))["abilities"]:
        old[a["id"]] = a

AV = ["#f0c040", "#fff2c8"]      # Avenger: gold and pale light
DF = ["#a8c8ff", "#ffffff"]      # Defender: silver-blue and white
SH = ["#ffe8a0", "#ffffff"]      # shared: warm white
HL = ["#c8e070", "#fff2c8"]      # heals: green-gold

A = {a["id"]: a for a in C["abilities"]}
S = {s["id"]: s for s in C["statuses"]}
C["abilities"] = [a for a in C["abilities"] if a["id"] != "wfillpal"]
A.pop("wfillpal")

def note(x, text):
    x["notes"] = (x.get("notes", "") + " " + text).strip()

# ---- names: Sentence is Pronounce now, and its three talents have their own names
NAMES = [("Shared Sentence", "Final Word"), ("Long Sentence", "Lingering Word"), ("Standing Sentence", "Branding Blows"), ("Sentence", "Pronounce")]
def rename(x):
    if isinstance(x, dict):
        for k, v in x.items():
            if k in ("name", "description", "notes") and isinstance(v, str):
                for a, b in NAMES: v = v.replace(a, b)
                x[k] = v
            else: rename(v)
    elif isinstance(x, list):
        for v in x: rename(v)
rename(C)
for x in C["statuses"]:
    for e in x.get("effects", []):
        if e.get("stat") == "moveSpeed": e["stat"] = "movementSpeed"

# ---- area rule stand-in: softCap 6 (gap 2)
def softcap(x):
    if isinstance(x, dict):
        if x.get("softCap") == 5: x["softCap"] = 6
        for v in x.values(): softcap(v)
    elif isinstance(x, list):
        for v in x: softcap(v)
softcap(C)
for i in ("sweeppal", "swdefpal", "ringxpal"):
    note(A[i], "Stand-in: softCap 6 stands for the rule that past 5 each hit is times the square root of 5 over the count; the engine scales by cap over count.")
note(S["tshsenpa"], "Stand-in: softCap 6 for the square-root area rule.")

# ---- Pronounce: more damage taken from you only (casterOnly), the sim's stand-in for the stored share
for i in ("ssentnpa", "sstsenpa"):
    for e in S[i]["effects"]:
        if e.get("stat") == "damageTaken": e["casterOnly"] = True
    note(S[i], "Stand-in: more damage taken from you while it lasts, which comes to about the same as storing a share of your damage and dealing it when it ends. A store can't be narrowed to damage on its holder yet.")

# ---- Outpouring keeps the sim's two extra charges, given back when it ends
note(S["soutpopa"], "Two extra Smite charges while it lasts, taken back when it ends, as tuned in the sim.")

# ---- talents: one list a tier, options marked by specialization
SPEC = {"tbedgepa": "avenger", "tdeepwpa": "", "tsteadpa": "", "twidelpa": "defender", "tqmercpa": "", "thlighpa": "avenger",
        "theldlpa": "defender", "tsmendpa": "", "tshsenpa": "avenger", "tlgsenpa": "avenger", "tstsenpa": "avenger",
        "tretlipa": "defender", "tlguarpa": "defender", "trdyshpa": "defender", "tlgdaypa": "avenger", "tforkdpa": "avenger",
        "tonelipa": "avenger", "ttwinvpa": "defender", "tkeptvpa": "defender", "tstvowpa": "defender"}
TDESC = {
    "tbedgepa": "A quarter of Hallowed Strike's crits, and a tenth of Sweeping Light's, clear Smite's cooldown. More of Hallowed Strike's do at 20, 30 and 40, up to about two thirds.",
    "tdeepwpa": "You hold 2 more wrath, and your swings give wrath more often, more so from 30.",
    "tsteadpa": "Every fourth Hallowed Strike gives a wrath, and every second one from 30.",
    "twidelpa": "Each enemy Sweeping Light hits has a 15% chance to give a wrath: 20% from 30, 30% from 50.",
    "tqmercpa": "Righteous Blow makes your next Tend instant.",
    "thlighpa": "While Renewal is healing you, your Smites heal you for 3% of your health.",
    "theldlpa": "While Renewal is healing you, each hit you block heals you for 2% of your health.",
    "tsmendpa": "Renewal goes off by itself when you fall under half health with a wrath to spend.",
    "tshsenpa": "When Pronounce ends, everything near the target takes about what Pronounce did to it.",
    "tlgsenpa": "Each Smite makes Pronounce last 4 s longer, up to 4 s more.",
    "tstsenpa": "Each Smite leaves a stronger, shorter Pronounce on its target: 60% more damage taken from you for 4 s.",
    "tretlipa": "Each hit you block during Raised Shield heals nearby allies slightly, and you more.",
    "tlguarpa": "Raised Shield spends up to 2 more wrath, and lasts longer for each.",
    "trdyshpa": "When your wrath is full, a swing or a hit on you raises your shield by itself for 4 s, for 2 wrath.",
    "tlgdaypa": "While Day of Wrath is on, each crit makes it last 2 s longer, up to 3 s more.",
    "tforkdpa": "During Outpouring, Smite also hits a second enemy near the target for twice as much.",
    "tonelipa": "Learn One Light in place of Outpouring: Outpouring and Day of Wrath at once, on one cooldown.",
    "ttwinvpa": "Vow can be on two enemies at once.",
    "tkeptvpa": "Each hit you take from a Vowed enemy makes the next ones hurt less, up to a limit.",
    "tstvowpa": "Taunt leaves Vow on its target by itself.",
}
for t, opts in C["talents"].items():
    for o in opts:
        sp = SPEC.get(o["id"], "")
        d = TDESC.get(o["id"])
        if sp:
            o["specializations"] = {sp: d}
            for g in o["grants"]: g["spec"] = sp
        elif d: o["description"] = d

def status(sid, name, effects, duration=None, kind="buff", **k):
    s = {"id": sid, "name": name, "kind": kind, "effects": effects, **k}
    if duration: s["duration"] = duration
    C["statuses"].append(s); S[sid] = s
    return s

def ability(aid, name, level, desc, effects, spec=None, **k):
    a = {"id": aid, "name": name, "description": desc, "level": level, "effects": effects, **k}
    C["abilities"].append(a); A[aid] = a
    if spec:
        for sp in C["specializations"]:
            if sp["id"] == spec: sp["abilities"].append(aid)
    return a

def talent(tier, tid, name, desc, sp, grants):
    o = {"id": tid, "name": name, "grants": grants}
    if sp:
        o["specializations"] = {sp: desc}
        for g in grants: g["spec"] = sp
    else:
        o["description"] = desc
    C["talents"].setdefault(str(tier), []).append(o)

mana = lambda pct: [{"resource": "mana", "percent": pct}]
wrath = lambda n: [{"resource": "wrath", "amount": n}]

# ---- the rest of the shared kit
ability("tendxpal", "Tend", 1, "Heals you or an ally for a fifth of your health. 1.5 s cast.",
        [{"type": "heal", "affects": "target", "amount": {"shareOf": {"of": "casterMaxHealth", "share": 0.2}}}],
        target="ally", range=90, castTime=1.5, cost=mana(6), school="holy", tags=["spell", "heal"])
status("sawexxpa", "Awed", [{"type": "control", "control": "stun"}], 4, kind="debuff", dispel="magic")
ability("awexxpal", "Awe", 4, "Stuns an enemy for 4 s.", [{"type": "status", "affects": "target", "status": "sawexxpa"}],
        target="enemy", range="melee", cooldown=30, cost=wrath(1), school="holy", tags=["control", "utility"])

AURAS = [("iron", "Iron", 4, "Allies near you take 5% less physical damage.",
          [{"type": "stat", "stat": "damageTaken", "school": "physical", "multiply": 0.95}], ""),
         ("swift", "Swift", 10, "Allies near you move 10% faster.", [{"type": "stat", "stat": "movementSpeed", "multiply": 1.1}], ""),
         ("calm", "Calm", 18, "Allies near you shrug off some spells.",
          [{"type": "stat", "stat": "damageTaken", "school": s, "multiply": 0.9} for s in ("holy", "fire", "nature", "frost", "shadow", "arcane")],
          "Stand-in: 10% less magic damage taken, for a chance to resist a spell outright, which the format can't say yet."),
         ("liberty", "Liberty", 28, "Stuns, roots, fears and slows on allies near you end sooner.",
          [{"type": "trigger", "on": "statusGained", "chance": 0.3, "effect": {"type": "dispel", "affects": "self", "dispels": ["stun", "root", "fear", "slow"], "count": 1}}],
          "Stand-in: a 30% chance to shake off each new stun, root, fear or slow, for loss of control that ends sooner, which the format can't say yet.")]
AID = {"iron": "airoxpal", "swift": "aswfxpal", "calm": "aclmxpal", "liberty": "alibxpal"}
for key, nm, lv, desc, eff, nt in AURAS:
    ally = status(f"s{key[:4]}apa", f"{nm} Aura", eff)
    if nt: note(ally, nt)
    mine = status(f"s{key[:4]}mpa", f"{nm} Aura", [{"type": "aura", "affects": "allies", "radius": 60, "status": ally["id"]}], group="palaura")
    note(mine, "One aura at a time: the group replaces the old one. It lasts until replaced.")
    ability(AID[key], f"{nm} Aura", lv, desc + " One aura at a time; it stays on until you pick another.",
            [{"type": "status", "affects": "self", "status": mine["id"]}], target="self", tags=["utility", "aura"])

fl = [status("sflirxpa", "Iron Flare", [{"type": "stat", "stat": "damageTaken", "multiply": 0.6}], 6),
      status("sflswxpa", "Swift Flare", [{"type": "stat", "stat": "movementSpeed", "multiply": 1.5}], 6),
      status("sflcaxpa", "Calm Flare", [{"type": "stat", "stat": "damageTaken", "school": s, "multiply": 0.4} for s in ("holy", "fire", "nature", "frost", "shadow", "arcane")], 6),
      status("sfllixpa", "Liberty Flare", [{"type": "immune", "controls": ["stun", "root", "fear", "slow", "incapacitate", "disorient"]}], 6)]
note(fl[2], "Stand-in: 60% less magic damage taken, for resisting most spells.")
flare = []
for (key, _, _, _, _, _), st in zip(AURAS, fl):
    w = [{"status": f"s{key[:4]}mpa", "on": "self"}]
    flare.append({"type": "status", "affects": "allies", "radius": 60, "status": st["id"], "when": w})
    if key == "liberty":
        flare.append({"type": "dispel", "affects": "allies", "radius": 60, "dispels": ["stun", "root", "fear", "slow", "incapacitate", "disorient"], "count": 3, "when": w})
f = ability("flarepal", "Aura Flare", 20, "Flares your aura for 6 s. Iron: the party takes 40% less damage. Swift: it moves 50% faster. Calm: it resists most spells. Liberty: it's freed from loss of control and immune to it.",
            flare, target="self", cooldown=120, gcd=0, tags=["cooldown", "utility"], cooldownGroup="flare")
note(f, "Meant to work while you're stunned or controlled; the format can't allow that yet, so it works only when you can act.")

ability("resurpal", "Resurrection", 8, "Brings a fallen ally back with half their health. Out of combat. 8 s cast.",
        [{"type": "resurrect", "affects": "target", "health": 50}], target="ally", range=90, castTime=8, cost=mana(20),
        school="holy", tags=["spell", "utility"], requires=[{"inCombat": False}])
ability("cleanpal", "Cleanse", 12, "Removes a disease and a curse from you or an ally.",
        [{"type": "dispel", "affects": "target", "dispels": ["disease", "curse"], "count": 2}], target="ally", range=90, cooldown=8,
        cost=mana(5), school="holy", tags=["spell", "dispel", "utility"])
status("sjudgxpa", "Judged", [{"type": "control", "control": "fear"}], 15, kind="debuff", dispel="magic", breaksOn=["damage"])
j = ability("judgepal", "Light of Judgement", 14, "An undead, demon or aberration cowers in place for 15 s, until hurt. 1.5 s cast; can be renewed.",
            [{"type": "status", "affects": "target", "status": "sjudgxpa"}], target="enemy", range=60, castTime=1.5, cost=mana(6),
            creatureTypes=["undead", "demon", "aberration"], school="holy", tags=["spell", "control", "utility"])
note(j, "Fear stands for cowering in place; the target holds still because it breaks on damage.")
ability("hushxpal", "Hush", 16, "Interrupts a cast, locking that school out for 4 s.", [{"type": "interrupt", "affects": "target", "lockout": 4}],
        target="enemy", range="melee", cooldown=15, gcd=0, school="holy", tags=["interrupt", "utility"])
status("sstfaxpa", "Stand Fast", [{"type": "stat", "stat": "damageTaken", "multiply": 0.8},
                                  {"type": "immune", "controls": ["stun", "knockback", "pull", "pushback"]}], 6)
ability("stfaspal", "Stand Fast", 26, "For 6 s you take 20% less damage and can't be moved or stunned.",
        [{"type": "status", "affects": "self", "status": "sstfaxpa"}], target="self", cooldown=90, gcd=0, tags=["defensive"])
ability("callbpal", "Call Back", 36, "Brings a fallen ally back in combat, with a third of their health. 2 s cast.",
        [{"type": "resurrect", "affects": "target", "health": 35}], target="ally", range=90, castTime=2, cooldown=600, cost=mana(20),
        school="holy", tags=["spell", "utility"])
status("sshelxpa", "Shelter", [{"type": "stat", "stat": "damageTaken", "school": "physical", "multiply": 0.0}], 6)
s = ability("shelxpal", "Shelter", 46, "An ally takes no physical damage for 6 s.", [{"type": "status", "affects": "target", "status": "sshelxpa"}],
            target="ally", range=90, cooldown=300, gcd=0, cost=mana(5), school="holy", tags=["defensive", "utility"])

# ---- Defender's
status("svowxxpa", "Vow", [{"type": "periodic", "every": 2, "does": "damage", "amount": {"attackPower": 0.04}, "school": "holy"},
                           {"type": "trigger", "on": "takeDamage", "effect": {"type": "threat", "affects": "caster", "multiply": 1.5}}],
       30, kind="debuff", limit=1)
note(S["svowxxpa"], "Stand-in: mob swings don't fire their own events yet, so the Vowed enemy is hurt a little over time and damage done to it makes you threat, in place of being hurt when it hits others.")
ability("vowxxpal", "Vow", 40, "Marks an enemy for 30 s. It's hurt over time, and damage done to it makes extra threat for you.",
        [{"type": "status", "affects": "target", "status": "svowxxpa"}], spec="defender", target="enemy", range=60, cooldown=10,
        cost=mana(3), school="holy", tags=["threat"])
ability("cometpal", "Come to Me", 50, "Everything within 30 ft must attack you for 4 s.",
        [{"type": "taunt", "affects": "enemies", "radius": 30, "duration": 4}], spec="defender", target="none", cooldown=120, gcd=0, tags=["taunt", "utility"])
ability("miracpal", "Miracle", 60, "Fully heals you or an ally.", [{"type": "heal", "affects": "target", "amount": {"shareOf": {"of": "unitMaxHealth", "share": 1.0}}}],
        spec="defender", target="ally", range=90, cooldown=600, gcd=0, school="holy", tags=["heal", "defensive"])

# ---- talent stand-ins that were "none" in the sim
S["tqmercpa"]["effects"] = [{"type": "trigger", "on": "cast", "abilities": ["rblowpal"], "effect": {"type": "status", "affects": "self", "status": "sqmerxpa"}}]
status("sqmerxpa", "Quick Mercy", [{"type": "modify", "abilities": ["tendxpal"], "change": "castTime", "set": 0}], 10, consumedBy={"abilities": ["tendxpal"]})
S["ttwinvpa"]["effects"] = [{"type": "none"}]
note(S["ttwinvpa"], "Needs a per-caster limit of two on Vow; Vow keeps its limit of one for now.")
S["tkeptvpa"]["effects"] = [{"type": "trigger", "on": "takeDamage", "effect": {"type": "status", "affects": "self", "status": "skeptxpa"},
                             "when": [{"status": "svowxxpa", "on": "target"}]}]
status("skeptxpa", "Kept Vow", [{"type": "stat", "stat": "damageTaken", "multiply": 0.98, "when": [{"status": "skeptxpa", "on": "self", "stacks": n}]} for n in range(1, 6)], 6,
       stacking="stack", maxStacks=5)
note(S["tkeptvpa"], "Stand-in: each hit you take from the Vowed enemy stacks 2% less damage taken, up to 5; the stacks time out rather than reset when it hits someone else.")
S["tstvowpa"]["effects"] = [{"type": "modify", "abilities": ["tauntpal"], "addEffects": [{"type": "status", "affects": "target", "status": "svowxxpa"}]}]
note(S["tstvowpa"], "A talent can't take a button away yet, so Vow's button stays.")
note(S["tstsenpa"], "A talent can't take a button away yet, so Pronounce's button stays.")
for o in C["talents"]["55"]:
    if o["id"] == "tonelipa": o["grants"].append({"ability": "onelipal", "spec": "avenger"})
A["onelipal"]["replaces"] = "outpopal"
A["onelipal"]["description"] = "Outpouring and Day of Wrath at once, on one cooldown. One Light talent."
note(A["onelipal"], "A talent can't take a button away yet, so Day of Wrath's button stays.")

# tier 35, movement
status("tdescepa", "Descend", [{"type": "modify", "abilities": ["rblowpal"], "change": "range", "set": 30},
                               {"type": "modify", "abilities": ["rblowpal"], "addEffects": [{"type": "move", "affects": "self", "kind": "leap", "to": "target", "height": 6}]}], kind="hidden")
status("treelipa", "Reel In", [{"type": "modify", "abilities": ["awexxpal"], "change": "range", "set": 30},
                               {"type": "modify", "abilities": ["awexxpal"], "addEffects": [{"type": "move", "affects": "target", "kind": "pull", "to": "self"}]}], kind="hidden")
status("tunstopa", "Unstopped", [{"type": "modify", "statuses": ["sfervrpa"], "statusEffects": [{"type": "immune", "controls": ["slow", "root"]}]}], kind="hidden")
status("twakexpa", "Wake", [{"type": "modify", "abilities": ["rushipal"], "addEffects": [
    {"type": "damage", "affects": "enemies", "around": "target", "radius": 10, "softCap": 6, "amount": {"attackPower": 0.3}, "school": "holy"},
    {"type": "status", "affects": "enemies", "around": "target", "radius": 10, "softCap": 6, "status": "sslowxpa"}]}], kind="hidden")
note(S["twakexpa"], "Stand-in: hurts and slows those around where you land, not along the path.")
status("sturnxpa", "Turn Back ready", [], 4)
ability("turnbpal", "Turn Back", 35, "For 4 s after Rush In, leaps you back 40 ft. Turn Back talent.",
        [{"type": "move", "affects": "self", "kind": "leapBack", "distance": 40, "height": 6}], target="self", gcd=0,
        requires=[{"status": "sturnxpa", "on": "self"}], tags=["movement"])
note(A["turnbpal"], "Stand-in: a fixed 40 ft leap back, since the format can't remember where you started.")
status("tturnbpa", "Turn Back", [{"type": "trigger", "on": "cast", "abilities": ["rushipal"], "effect": {"type": "status", "affects": "self", "status": "sturnxpa"}}], kind="hidden")
talent(35, "tdescepa", "Descend", "Righteous Blow works from 30 ft away, and you leap to the target.", "", [{"status": "tdescepa"}])
talent(35, "treelipa", "Reel In", "Awe works from 30 ft away and pulls the target to you.", "", [{"status": "treelipa"}])
talent(35, "tunstopa", "Unstopped", "Nothing can slow or root you during Fervor.", "avenger", [{"status": "tunstopa"}])
talent(35, "twakexpa", "Wake", "Rush In also hurts and slows the enemies around where you land.", "defender", [{"status": "twakexpa"}])
talent(35, "tturnbpa", "Turn Back", "Learn Turn Back: for 4 s after Rush In, leap back 40 ft.", "defender", [{"status": "tturnbpa"}, {"ability": "turnbpal"}])
C["talents"] = {k: C["talents"][k] for k in sorted(C["talents"], key=int)}

# ---- descriptions for the sim's abilities
DESC = {
    "hstrkpal": "A weapon strike with holy light. Shares its cooldown with Avenger's Sweeping Light.",
    "rblowpal": "A heavy holy blow. Costs 2 wrath for Avenger.",
    "renewpal": "Heals you a little over several seconds.",
    "smitepal": "An instant bolt of light from up to 90 ft, with a much higher crit chance; crits give wrath. Holds a second charge from 20.",
    "fervrpal": "For 12 s each of your hits does a small extra holy hit. Costs 1 wrath; 12 s cooldown, off the global cooldown.",
    "sweeppal": "Hits the target and those beside it. Shares Hallowed Strike's cooldown.",
    "outpopal": "Two extra Smite charges for up to 10 s.",
    "ringxpal": "Hits everything around you.",
    "sentnpal": "Marks an enemy from up to 60 ft. For 18 s it takes 55% more damage from you.",
    "dowrapal": "For 5 s, Righteous Blow costs no wrath and hits 50% harder.",
    "llighpal": "A pillar of light on the target that burns it for 8 s.",
    "tauntpal": "Makes an enemy attack you for 4 s.",
    "swdefpal": "Hits the target and those beside it, slowing them by 30% for 6 s. High threat.",
    "rushipal": "Rushes to an enemy up to 75 ft away and hits it as you land. For 5 s after, your threat is far higher.",
    "rshldpal": "For 6 s you block most hits, and each block strikes back with holy light. Costs 2 wrath. Holds 3 charges; each comes back 36 s after it's used, so it's up at most half the time.",
    "unbrkpal": "For 12 s you take 40% less damage.",
}
for k, v in DESC.items(): A[k]["description"] = v

# ---- Devotion, the mastery: one class-wide status, each spec's part gated on its spec status
S["smastxpa"]["description"] = ("Avenger: each wrath you spend on Righteous Blow, Fervor or Renewal adds a stack, and your next Smite or "
    "Hallowed Strike uses them all up to hit harder for each. Defender: while Raised Shield is up you take less damage and make more threat. "
    "Mastery makes both bigger.")
note(S["smastxpa"], "Stand-in: a spend trigger fires once a press, not once a point, so Righteous Blow (2 wrath) has a second trigger for its second stack. One mastery name serves both specs.")
S["smavstpa"]["description"] = "Your next Smite or Hallowed Strike hits harder for each stack."
C["mastery"]["description"] = S["smastxpa"]["description"]
note(A["rshldpal"], "Charges recharge side by side, so 3 charges on 36 s each is one shield per 12 s on average.")
note(A["llighpal"], "Hurts only; the heal for allies in the pillar needs a second effect area and isn't in yet.")
note(A["rblowpal"], "Avenger's passive sets the wrath cost to 2 and drops the cooldown.")

# ---- looks and sounds, borrowed from the old classes and recoloured
LOOK = {  # ability: (source ability, icon, colours)
    "hstrkpal": ("gleamikn", "crystal-shine", SH), "tendxpal": ("soothecl", "healing", HL), "rblowpal": ("wrathckn", "winged-sword", SH),
    "awexxpal": ("stunnmnk", "knockout", SH), "renewpal": ("mendimnk", "regeneration", HL), "resurpal": ("awakencl", "ankh", HL),
    "cleanpal": ("cleardcl", "holy-water", HL), "judgepal": ("glarecl0", "sun-radiations", SH), "hushxpal": ("quellcl0", "silenced", SH),
    "stfaspal": ("holdthkn", "shield-impact", SH), "callbpal": ("revericl", "hourglass", HL), "shelxpal": ("holdthcl", "healing-shield", SH),
    "flarepal": ("dawnchcl", "heraldic-sun", SH),
    "airoxpal": ("ramparkn", "guarded-tower", SH), "aswfxpal": ("fleetdcl", "wingfoot", SH),
    "aclmxpal": ("nightvcl", "lotus-flower", SH), "alibxpal": ("unshamnk", "crossed-chains", SH),
    "smitepal": ("lanceocl", "sun-spear", AV), "fervrpal": ("fervorkn", "strong", AV), "sweeppal": ("arcan1kn", "radial-balance", AV),
    "outpopal": ("wakethkn", "spiral-bloom", AV), "ringxpal": ("sleepecl", "linked-rings", AV), "sentnpal": ("supprekn", "interdiction", AV),
    "dowrapal": ("unbrokcl", "spiked-halo", AV), "llighpal": ("watchfcl", "cross-flare", AV), "onelipal": ("blindicl", "forward-sun", AV),
    "tauntpal": ("calloukn", "screaming", DF), "swdefpal": ("widewakn", "shield-reflect", DF), "rushipal": ("onrushkn", "sprint", DF),
    "rshldpal": ("shieldkn", "round-shield", DF), "unbrkpal": ("unbrokkn", "defensive-wall", DF), "vowxxpal": ("censurkn", "manacles", DF),
    "cometpal": ("beckomnk", "beckon", DF), "miracpal": ("deeprecl", "heart-wings", HL), "turnbpal": ("returmnk", "return-arrow", DF),
}
ANIM = {"airoxpal": "shout", "aswfxpal": "shout", "aclmxpal": "castBig", "alibxpal": "shout", "rushipal": "bigAttack",
        "cometpal": "shout", "turnbpal": "none", "vowxxpal": "cast", "rshldpal": "castSelf", "hushxpal": "punch"}
for aid, look in LOOK.items():
    a = A[aid]; src = old[look[0]]
    a["icon"] = look[1]; a["iconColors"] = [look[2][0]]
    a["animation"] = ANIM.get(aid) or src.get("animation") or "castSelf"
    vis = copy.deepcopy(src.get("visuals", []))[:3]
    for v in vis:
        if "colors" in v: v["colors"] = list(look[2])
    if vis: a["visuals"] = vis
    a["sounds"] = copy.deepcopy(src.get("sounds", []))[:3]
missing = [a["id"] for a in C["abilities"] if a["id"] not in LOOK]
assert not missing, missing

C["description"] = ("A holy warrior in mail, then plate, with mana for everyday prayers and wrath, up to 4, that comes from swings, "
                    "hits and crits. Avenger smites at range and burns with holy light; Defender holds enemies with a shield and Vows.")
C["notes"] = ("Draft stock Paladin, levels 1 to 60, built from the class plan (plans/classes-simple-four-paladin.md) at the tuned numbers "
              "in the design clone's tmp/simple-four/pal_final28.json. The hidden statuses named Defender might, threat and toughness, "
              "Avenger sweep, Rush In rank, Second Smite charge and Talent rank are level ranks the tuning set. A talent can't grow by level yet, so the level 15 talents grow through Talent rank statuses given at levels that only act while you have the talent.")
C["startingGear"] = {"weapon": "greatsword"}
for sp in C["specializations"]:
    if sp["id"] == "avenger": sp["description"] = "Smites at range and burns with holy light: Smite, Sweeping Light, Pronounce and Day of Wrath."
    if sp["id"] == "defender": sp["description"] = "Holds enemies with a shield: Sweeping Light, Rush In, Raised Shield, Vow and Unbroken."
json.dump(C, open(sys.argv[1], "w"), indent=2)
print("abilities", len(C["abilities"]), "statuses", len(C["statuses"]))
