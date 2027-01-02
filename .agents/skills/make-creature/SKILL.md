---
name: make-creature
description: Make a creature or NPC kind for a package with delvedit, with its look, level range, numbers, abilities, tactics and loot, aimed at the balance targets. Use when asked for a new creature, a variant of one, or a change to a creature's look, levels or numbers.
---

# Make a creature

A creature is a record in a package. Make it in the package that should own it: a creatures package such as `stock/stock-gameplay` when any World might place it, or the World's own when only that World will. It can use only what its package and those it needs have. [edit-world](../edit-world/SKILL.md) has the commands and how to work safely.

## Ask first

One at a time, skipping what the request answers:

1. What is it, how does it fight, and where does it live?
2. What levels does it suggest, lowest to highest? A placement that sets none of its own is put up at these, and any placement can set others: its numbers come from the level it spawns at.
3. How dangerous is it for its level: a weak mob, a normal one, an elite, a rare or a boss?
4. Melee, archer or caster? Hostile or neutral? Does it hide?
5. An existing body as it is, or with new colours?

## See what there is

```sh
delvedit unit-choices $W --packages $P              # bodies, kits and their abilities, statuses, loot
delvedit get $W creatures                           # ids, and one record with an id after
```

Start from a creature that fights the same way. Read it, and copy what fits.

## Make it

```sh
delvedit creature add $W --name "Marsh Skulker" --packages $P --fields '{
  "id": "marsh-skulker", "family": "kobolds", "creatureType": "humanoid",
  "look": {"body": "kobold", "loadouts": [{"weapon": "dagger", "weaponStyle": "crude"}]},
  "levels": [4, 8], "reaction": "hostile", "stealthed": "stock-gameplay:humanoid/sneak",
  "attack": {"speed": 1.6}, "health": 0.85, "damage": 1.15, "armor": 0.8,
  "abilities": ["stock-gameplay:humanoid/strike"], "tags": ["melee"], "notes": "Reed beds, by night."}'
```

`"seesStealth": true`, on a creature or on one placement of it, makes a stealth seer: it notices a stealthed player anywhere in its aggro radius, and shows a glowing ball over itself while you're stealthed. Set it on placements where sneaking past everything would be too easy, and check them with `delvedit map --aggro`.

`creature change` changes fields, and `creature part` one entry of a list. `npc` has the same commands for kinds of NPC.

### Its look

- `look.body` is a bare id, such as `"bandit-lord"`, with no package in front. With one, no model is found.
- Use the smallest change that gives the look: a body as it is, then `coloration`, then `scale`, 0.5 to 4, past 2 only for a boss, such as a critter grown to read as one. New colours for a body go in the package's own `records/colorations/<body>.json`, as `{colorations, patterns}`, so a Land colours a stock body without changing stock. They're worn only by creatures that name them. A body file's own specialty look, such as a sickness or a curse, takes `weight` 0 for the same: a creature that names no coloration never picks it.
- A creature needs a body that exists. If none fits, say so, and offer the nearest.
- A body on a person's skeleton is drawn on its people's person models: `people` in its look names them, so `"people": "orc"` draws it on `person-orc-broad`, `-even` or `-curved` by body type. Players and plain people leave it out, for `person-broad` and its siblings. The package check refuses a body whose people has no models, or whose look names an option they don't offer.
- `variants` is how many looks its mobs have: 1 for slimes, snakes and bugs, 3 for other beasts. Leave it out where gear varies.

### Its numbers

`health`, `damage` and `armor` are shares of a normal mob's at its level, so they keep pace as it levels. Swing damage goes with `attack.speed`, so a fast one does the same damage in smaller hits. `classification` multiplies them again:

| | Health | Damage |
|---|---|---|
| trivial | 0.5 | 0.5 |
| normal | 1 | 1 |
| elite, built for one player, in a pull | 1.25 | 1.25 |
| `soloPull` on its placement, on top: a field elite or a miniboss, half again as big | 2 | 2 |
| boss | 10 | 2.5 |
| `rare: true`, on top | 1.4 | 1.2 |

Fight in one of these styles, or have a reason not to:

| Style | `attack.speed` | `health` | `damage` | `armor` |
|---|---|---|---|---|
| quick | 1.4 | 0.85 | 1.15 | 0.85 |
| brute | 2.8 | 1.25 | 0.9 | 1 |
| armored | 2.2 | 0.9 | 0.95 | 1.7 |
| frail | 1.6 | 0.7 | 1.1 | 0.6 |
| lumbering | 2.6 | 1.3 | 0.85 | 0.6 |
| guard | 2.2 | 1 | 0.95 | 1.3 |
| skulker | 1.6 | 0.85 | 1.15 | 0.8 |

- A caster takes 0.85 health and armor and 0.73 damage, with a ranged `attack`: a `range` and a `school`.
- An archer takes 0.92 armor.
- A critter is `trivial` and `neutral`, with no numbers of its own.

[Balance](../../../docs/balance.md) says how long a normal mob should take to kill and what it should cost. Kill time goes with `health`, and cost with `health` times `damage`. Check one that's meant to be harder or easier with [a class sim](../make-class/SKILL.md#5-tune-it) that names it.

### What it does

- `abilities` name a kit's, as `<kit>/<ability>`, with the package in front when it's another's. Any creature can use any kit. `params` size an ability where the kit lets it.
- `tactics` picks between them: at random unless you give `priority` or `rotation`.
- A kit ability's `summon` effect with a `creature` brings that creature as adds, `count` of them, spread `radius` ft round the summoner. They fight its foes inside its leash, go when it gives up or when the summon's `lasts` seconds are up, fight on when it dies, and give no rewards unless `skipRewards` is false. Each creature comes once a fight, unless the summon says `again`: then it comes each time the ability's used, its cooldown setting the pace of the waves. A summon that names spots `at` brings one add at each of those spots on its summoner's placement, in turn. Place the spots in Build's units panel. `unit check` flags a spot the placement lacks. `health` brings each add at that percent of its health, such as a partner called back at half: `{"type": "summon", "creature": "raptor-mate", "health": 50}`.
- A creature's ally ability goes on itself unless it says `aim`: `summoner` for the boss that brought it, `hurt` for the most hurt ally within 100 ft, itself too, or `creature` for the nearest mob of `aimCreature`. The mob walks into range of that ally before it casts, and with no such ally it fights on.
- A status condition counts only statuses its judge put on, unless it says `"from": "anyone"`. So a boss can mark an add for the add to act on: the boss puts a status on it, and the add's ability requires that status on itself from anyone. Give the add nothing else it can use while marked, with a `not` on its other abilities, or it keeps fighting instead of going.
- A status with a `size` effect, `multiply` 1.1, makes the unit it's on 10% bigger for each stack, up to twice its size, so a creature its allies feed can grow as they do. Its reach grows with it, and its body eases to each new size.
- A `threat` effect a mob puts on itself works on its whole table: `{"type": "threat", "affects": "self", "clear": true}` wipes everyone's threat on it to nothing, so the tank has to take it back, and `multiply` scales everyone's.
- A status's trigger `on` `statusExpires` fires only when it runs its full time, not when it's broken, dispelled or consumed, so a fuse a player has to put out blows up only if they don't: `{"type": "trigger", "on": "statusExpires", "effect": {"type": "castAbility", "affects": "self", "ability": "fen/burst"}}`. `statusEnds` fires either way.
- An ability another casts with `castAbility`, itself or through a status it puts on, comes with the creature without being in `abilities`, and its tactics never pick it on its own. Within a kit, name one of the kit's own by its bare name, such as `"ability": "burst"`. `creature check` lists a cast of an ability there isn't.
- An ability with `"uninterruptible": true` can't be interrupted, so its answer has to be something else, like breaking a shield or running: a stun still stops it. Give it a cast players can see.
- An enemy ability aims too: `"aim": "notTank"` goes on a foe other than the one it fights, at random, or on that one when it fights only one, so it still works alone, and `"farthest"` on the foe farthest from it. A condition `{"targetIs": "tank"}` holds on the foe it fights, so `{"not": {"targetIs": "tank"}}` keeps an effect off its tank.
- To hit back whoever hits it, give a status on itself a trigger `on` `takeDamage` that damages the `target`, the hitter, by a share of the hit, narrowed by `hit` (`melee` or `ranged`) or `schools`: `{"type": "trigger", "on": "takeDamage", "hit": "ranged", "effect": {"type": "damage", "affects": "target", "amount": {"shareOfTrigger": 0.5}}}` throws half of each spell or shot back.
- Add `onDeath`, `aggroRadius`, `speed` or `resists` only when the idea needs them.
- A ranged ability on a melee creature makes it back away to use it, and its fights drag. Leave ranged abilities off unless it's meant to kite.
- Keep knockbacks away from drops and ledges. A knockback the server has to undo resets the fight.
- Loot is gold, junk and rolled gear unless the request says. `loot-table` makes a table to share.

### Phases, for a boss

A boss fights as its own fields say until its `phases` take over, each in order. Give each phase `starts`, a set of triggers where whichever comes first starts it: `healthBelow` (a percent), `fightSeconds`, `phaseSeconds` (since the phase before began) or `addsDead` (the adds it brought in that phase are all dead). A phase lasts at least `minSeconds`, 4 when left out, before the next can start, so one big blow can't skip a phase.

- `tactics` replaces its tactics while the phase lasts. A phase without one keeps what it had. Abilities only a phase uses don't need to be in `abilities`.
- `enter` is an ability it uses as the phase starts: a roar, a heal or a summon. For anything else, like hitting harder, have that ability put a status on it.
- `untouchable` is how many seconds nothing can target or hurt it as the phase starts.
- `spot` names a spot on its placement. It goes straight there and fights from there till the phase ends, using its abilities and swinging at whoever's in reach. With `away` it's out of reach there: nothing targets it, hurts it, reaches it with an area or puts a status on it. Give its placement the spots with `unit change --id ID --set '{"spots": {"perch": [X, Y, Z]}}'`, inside its leash.
- A boss that leaves the fight for a while, to hide in a pool or climb out of reach, does it in an intermission, not a phase. Intermissions stop once a later phase starts, so one that starts at 30% health ends the hiding for good.
- `intermissions` take the same fields, and `leave`, an ability it uses as it ends, such as bursting up out of the ground it hid in: `"leave": "fen/erupt"`. One breaks into the phase it's in and goes back when one of its `ends` triggers fires, `phaseSeconds` counting from when it began. With `every` it comes again that many seconds after it last ended.
- `bossTrack` names the music its fight plays for those near, a boss track as `<package>:<name>` (stock-audio's are in its `assets/bosses/`, each with the moods and foes it suits) or one of the World's own by its name. Its intro plays as the fight starts, then each phase's loop in turn, the track's phases matching the boss's: its own fields are the first, each listed phase the next. Intermissions keep the phase's loop. It ends with the track's victory as the boss dies or its wipe as the fight resets, and the place's music comes back. The creature form picks it under Phases. Pick one by its `suits` tags, such as "highway" for a bandit on a road or "den-of-teeth" for a beast's lair.
- A sweep or wave that runs longer than the room draws the fight past the boss's leash, and it resets. Fit every area to the room it's used in.
- An enrage is a phase that starts on `fightSeconds`, entering with an ability that puts a hard-hitting status on it.
- To make players move, give an ability an `effectArea` that harms. It covers every surface facing up inside its `form`: a `circle` (the default, reaching `height` ft up and down, 10 when left out), a `line`, a `sphere`, a `tube` or a `cone`. Players see it as a red sheet over what it covers. `warning` shows it faintly for that many seconds before it lands, sweeping at 2, 1 and half a second left. `grows` sizes it from one share of its radius to another, evenly or by `growth` (`easeIn`, `easeOut`, or `pulse`, out and back), `path` or `chases` with `speed` move it, `areaColor` and `areaLook` (flames, mist, sparks or ripples) change how it's drawn, and `mobsAvoid` keeps the mobs it harms out of it. An area is harmful when it deals damage or puts on a debuff; `harmful` says otherwise. `from`, [along, across] in feet, lands an area that far from where its ability lands, turned the way it faces, and its `path` runs from there. Give one ability several areas with offsets and the same path to sweep a broken wave across a room, with gaps to step through. `turn` turns an area that many degrees to the right of the way its caster faces, its `from` and `path` with it, so a tail sweep is a cone with `"turn": 180`. An area's damage with `"split": true` is shared among everyone inside it, so players soak a blow together.

### Layers, for a boss that fights at many levels

A boss's own fields are its base kit. Its `layers` switch more on by its mob's level: each has a `name`, a `minLevel` and maybe a `maxLevel`, and brings `abilities`, `tactics` (ability ids put first in its tactics, and in each of its phases' and intermissions' that has its own), `phases` and `intermissions`. A layer's phase comes after the creature's, or before the one it names in `before`. A layer with a `maxLevel` is a simpler stand-in that a later layer replaces, so give the two different abilities, not one ability with other params: each ability id has one set of params in a kit. Abilities of a layer that's off at the mob's level are never used.

```json
"layers": [
  {"name": "plain slam", "maxLevel": 29, "abilities": ["giant/slam"], "tactics": ["giant/slam"]},
  {"name": "quake", "minLevel": 30, "abilities": ["giant/quake"], "tactics": ["giant/quake"]},
  {"name": "rocks", "minLevel": 20, "phases": [{"name": "Rockfall", "before": "Enraged",
    "starts": {"healthBelow": 60}, "enter": "giant/callRocks"}]}
]
```

Give each boss its own order: one gets adds first and a tank hazard later, another the reverse. Aim at 1 or 2 abilities at level 10 and up to 5 to 8 at the top. `unit check` checks a placement at each level where a layer switches, and says from which level a problem comes.

Every boss room is at least 80 ft across. A boss that needs more asks for it in `room`: `cover` (pillars or walls to hide behind), `platform` (ground raised over the floor), `openSky` (no roof) or `water` (water to swim in). `unit check` and `check ready` list a placed boss that lacks one: cover is two objects that block fully and stand 5 ft tall or more, or structures, within 45 ft; a platform is a spot on its placement named `platform`, or ground 6 ft or more over its own within 45 ft; open sky is not in a cave or on a structure's floor; water is water deep enough to swim in within 45 ft. A cave's own rock pillars don't count as cover, so a cave boss room that has them should say so in the plan instead. Tag a boss that plays well alone `solo`, so a solo dungeon can draw on it; a boss whose twist needs a group goes without.

A boss room has spots every boss can count on, named in families: `edge-1`, `edge-2` and on round its edge, where adds come in, and `far-1`, `far-2` and on, a few places far across it. A summon `at: ["edge"]` brings its adds at the placement's edge spots, each at the next in turn from one picked at random, and a phase or intermission with `spot: "far"` goes to the far spot farthest from whoever it's fighting. With none of the family on its placement, the summon spreads its adds round the boss by `radius` and the phase stays where it is, so a stock boss works in any room. `unit check` and `check ready` note a boss that uses a family its placement has none of, and the spots list offers `edge-1` or `far-1` to place.

### Objects a boss brings

A creature with `"object": true` is a thing, such as a totem, a crystal or a nest: it never moves, turns or swings, and uses its abilities from where it stands. Breaking it is killing it, so give it health and armor like any add, and a body that reads as a thing (one with no walk, such as a wisp or an orb's, till stock-models has totems). A boss brings it with a summon, like an add, and it goes when the boss dies. Two twists come of it:

- **Break the channel.** The boss channels an `ally` ability on it, aimed with `"aim": "creature", "aimCreature": "<the object>"`, whose effect stacks a status on the boss itself each tick. Any channel on a unit stops when that unit dies, so breaking the object stops the boss growing.
- **Switch off the spawners.** The object's own ability is a summon that says `again`, its cooldown the pace of the waves: adds keep coming till players break it.

```json
{"id": "drawing-crystal", "name": "Drawing Crystal", "family": "crystals", "object": true,
 "look": {"body": "wisp"}, "health": 0.6, "armor": 1.5, "tags": ["object"]}
```

with the boss's kit holding, say, `callCrystal` (a summon of `drawing-crystal`, `count` 1, `at: ["far"]`) and `drawPower` (`"target": "ally", "aim": "creature", "aimCreature": "drawing-crystal", "channel": {"duration": 12, "ticks": 6}`, an effect putting a stacking `empowered` status on `self`). Players can't switch an object off by using it yet: breaking it is the way.

Every phase starts over when the fight resets. `unit check` flags a spot the placement lacks or keeps outside its leash, and an away phase with nothing but health to end it, since nothing can hurt it then: end it with time or adds.

## Names

- The id is the name in lowercase with dashes, such as `marsh-skulker`. Never change one that's in use, since spawns point at it.
- `family` groups it with its kind. [The glossary](../../glossary.md#creature-names) has what name endings mean.
- Run the name and the look through [check-ip](../check-ip/SKILL.md).

## Check it

1. `delvedit creature check $W --packages $P` lists what's wrong with every one.
2. Draw it from each side, beside someone 6 ft tall for size: `delvedit picture $W creature:ID --angles 4 --person --out ID.png --packages $P`. Draw it with `--pose walk`, `run` and `dead` too.
3. A creature placed where its own `levels` don't fit keeps them, so set `levels`, and `classification` for a dungeon's pulls, on each placement. After a change to many placements at once, count the placements by creature and classification to confirm it, since a filter that matches nothing fails silently.
4. Say what you made: its levels, style, abilities, and anything you picked yourself.
