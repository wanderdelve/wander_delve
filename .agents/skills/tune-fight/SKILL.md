---
name: tune-fight
description: Sim a boss or a pull with the bot sim and tune its numbers toward the targets for win rate, fight length and health left, with a dungeon's solo buffs when it's built for one, and find fights that reset or that the bot can't judge. Use when a boss or pull is made and needs its numbers checked, when a fight feels too hard or too easy, or when build-dungeon calls for tuning.
---

# Tune a fight

The bot sim plays a fight many times, headless, on the game itself, and says how it went. Tune each boss and each wing's hardest pulls with it, then leave the rest alone.

## Set it up

A config file names the World or package, the class, the level, the creature, and how the bot plays:

```json
{
  "world": "/path/to/fragment/dungeons/toll-span",
  "class": "stock-gameplay:paladin", "specialization": "retribution", "level": 13,
  "creature": "baron-hale", "distance": 20, "limit": 300,
  "sloppiness": "good", "alone": true
}
```

- `creatureLevel` sets the boss's level apart from the bot's. A boss with layers fights differently at each level, so sim it at a low, a middle and a top level, and at each level where a layer switches on.
- `alone: true` gives the fight a dungeon for one's solo buffs: a boss gets 6 times its health and 1.5 times its damage. Always set it for a solo dungeon. Without it, every boss looks unbeatable.
- `level` is the dungeon's top level for its last boss, and the level a player would be at for the others.
- `limit` is the longest a fight may run, in seconds. Make it past the enrage.
- A boss whose phases, intermissions or summons name spots needs them in the sim too, or those parts never run: give it as a unit with `spots`, each `[x, y, z]` feet from the arena's middle, as its placement has them round it, such as `{"creature": "kragg", "at": [0, 0], "spots": {"pool": [0, 0, 40]}}`. A spot high over the floor holds a boss in the air. Give a boss that uses spot families its `edge-1`, `far-1` and the rest round the arena's rim, as a boss room has them.
- Set `arena` to the room's radius in feet, such as 50 for a 100 ft cavern. The default arena is 200 ft across, so a boss following the bot as it steps out of circle after circle can drift past its 150 ft leash, go home at full health, and never die. A fight that times out with the boss's health jumping back to full is that.
- For a pull, or a boss with escorts, give `units`, each a `creature` and an `at` in feet from the first, and `"targeting": "focus"`. Give `classification` to class them, such as `"elite"` for a dungeon's pulls.

Run it from the repo, with the packages it needs:

```sh
DELVE_PACKAGES=$P target/release/wanderdelve-botsim --runs 20 boss.json
```

Use 20 runs for a boss and 10 for a pull. `--log FILE` writes everything the bot heard on the first seed, to see why a fight went wrong. Run one sim at a time, since they share the machine.

## The targets

With a good bot:

| Fight | Wins | Length | Health left |
|---|---|---|---|
| A boss | 20 of 20 | 80 to 120 s | 20 to 30% |
| The hardest pull of a wing | 10 of 10 | | 20 to 28% |

A fight that's won every time with plenty of health to spare is too easy. One that loses even once with a good bot is too hard for a solo dungeon.

## Tune it

Change one thing at a time, and run again.

1. **Sim the whole fight.** Include the escorts and adds as placed: a boss that's fine alone can be too hard with its two crossbowmen.
2. **Tune the adds first.** When adds deal most of the damage, make them weaker or come less often before touching the boss. The log shows who dealt what.
3. **Then the boss's numbers**: `health` for the length, `damage` for the health left. Tune `health` at level 35. The game scales a boss's health at other levels so its fight lasts about as long as at 35 ([bosses](../../../docs/balance.md#bosses)), so a boss that lands at 35 should land near the same length at 10 and 60. Change `health` for a gap there only when its layers change the fight; a gap every boss shares is the classes' to close.
4. **Then its abilities' `params`**, such as a volley's damage or cooldown.

Write each change and its result in the plan, under the boss.

## When a fight goes wrong

- **Health jumps back near full**: the fight reset. A knockback the server undid put the bot back, or a sweep drew the fight past the boss's leash. Take the knockback away, fit the sweep to the room, or widen the leash.
- **The fight drags far past 120 s, with little damage taken**: the boss is backing away to use a ranged ability. Take it away unless it's meant to kite.
- **Losses from one ability**: that ability is too strong, or its warning is too short to step out of. Give it at least 1.5 s.
- **No damage dealt, every run timed out**: the mob keeps its distance with a ranged `attack`, and the bot never reaches it. Give it a melee swing.
- **Who hurt the bot**: `--log` a run and total the damage by who dealt it and with what. Tune whatever deals the most first.

## What the bot can't judge

The bot steps out of marked circles, but it doesn't dodge travelling waves, cones or lines well, and it stands in a lasting pool once it's landed. A boss built mostly on those sims harder than it plays. Don't tune it down to the sim: tune its other parts, and list it for a human play with what to watch for.

## Say what you found

For each fight: wins, length, health left, what you changed, and whether it needs a human play.
