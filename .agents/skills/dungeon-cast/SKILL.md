---
name: dungeon-cast
description: Make a dungeon's cast from its layout, with its own creature family in a shared livery, trash for each wing with one mechanic fitting its place, and bosses whose fights come from the spaces they stand in, with their kit of abilities and statuses. Use when a dungeon's layout is settled and it needs its creatures, or when build-dungeon calls for its cast.
---

# Cast a dungeon

Start from the plan [dungeon-layout](../dungeon-layout/SKILL.md) wrote. This fills its "Trash roster" and "Bosses" sections, then makes the records. [make-creature](../make-creature/SKILL.md) has the fields, numbers and commands: this skill says what to make.

Write everything in the plan first, then make the records. Make each boss after its wing is built, since the build shows what its space really offers.

## 1. The dungeon's own family

Give the dungeon one household of its own, so its people read as one band and not as any stock creature. Use a new `family` in the dungeon's package, such as `hales-men`, over stock bodies:

- **A livery.** `look.colors` with `primary`, `secondary` and `paint` lists, and the same colours on each loadout's armour. Two dark colours and one bright accent works: black with a mustard band. Colorations hold only skin, hair and eyes, so the livery goes in the look.
- **Loadouts** swapped for the role: a cook with a cleaver, a guard with a shield, a crossbowman with a crossbow.
- **Bodies** from the people set that fits, one shape per role, such as a burly bruiser or a wiry footpad. `delvedit unit-choices $W --packages $P` lists them. `look.body` is a bare id.
- **A body of your own**: copy a stock body's file into the package's `assets/bodies/`, change its build or gear, and give it a metadata file beside it, `assets/bodies/<id>.json` holding `{"name": ..., "file": ...}`. Without one, validate says no asset's metadata names it.
- **Check what a people set offers** before planning a look. Some have no trappings, faces or jewelry, such as beastfolk. No command lists them yet (#871): the character-models builder's `people.rs` says what each set takes.

Beasts and monsters that live in the place can stay stock: the gnolls in a kennel, the rats in the scaffolds. Set their `levels` and `classification` on each placement, since they keep their own otherwise.

## 2. Trash from the wings

For each wing, list who'd really be there: collectors at a toll booth, a cook in a tavern, rats on scaffolds. Each kind gets one mechanic that fits its place:

| Place | A mechanic that fits |
|---|---|
| a tower or balcony | a crossbowman shooting down |
| a side alley | a cutpurse in stealth, opening with a low blow |
| a scaffold or ledge | a haymaker that knocks you off a level, onto a floor below, never into a fall that kills |
| a kitchen | a cleaver that bleeds |
| a counting room | a caster at the back with hexes |
| a kennel or lair | beasts in pairs, or a swarm of small ones |

Aim for 8 to 14 kinds in all, and 3 to 5 pulls a wing. Each pull is led by an elite or two, with one or two normal mobs. Give each wing a mix it doesn't share with the last.

Numbers start from make-creature's styles. Keep adds and swarms weak: 0.35 to 0.5 health, 0.5 damage. Most of a fight's danger should come from the elites and the boss.

Write the roster as a table in the plan: where, who, body, and what they add.

## 3. Bosses from their spaces

A solo boss follows one shape:

- **One thing to watch for**, that comes from its space: loads dropping from the ropes it cuts, hounds out of its kennels, crossbowmen shooting from its towers, a pool it hides in. Mark every harmful area with a `warning` of 1.5 to 2 s.
- **A melee swing or two**, with a cone or circle to step out of.
- **A harder turn late**, as a phase below 50% or 30% health: the mechanic comes faster, more adds come, or it drops the mechanic and hits harder.
- **An enrage** at 4 or 5 minutes, a phase on `fightSeconds`.
- **Its music**, a `bossTrack` picked by its `suits` tags.

Some patterns that worked:

- **Escorts on high ground**: two crossbowmen on towers the boss can't climb, each with a ladder up. Killing one halves the volleys.
- **Adds from named spots**: a summon with `at` naming spots on the boss's placement, such as the kennels. Set the `spots` on its unit.
- **Leaving the fight**: an intermission with `spot`, `away`, `every` and `ends` `addsDead`, so it hides in its pool while adds come, and comes back once they're dead.
- **A sweep with a gap**: several areas with offsets on one path, so a line crosses the room with a gap to step through. Keep it inside the room.
- **Flying**: nothing flies, but an intermission's `spot` high over the floor moves the boss straight up to it and holds it there. A spot 50 to 60 ft up, with `away`, `every` and `ends` `phaseSeconds`, is a dragon taking to the air and raining fire down. Check the room's roof clears the boss at that height.

Avoid these, which broke fights:

- Ranged abilities on a melee boss. It backs away to use them, and the fight drags.
- A ranged `attack`, such as `"range": 30` on a caster's swing, on a boss or on trash. It keeps its distance, and the bot never lands a blow. Give casters a melee swing, and their spells as abilities.
- A lasting area the player has to stand near, such as a pool that burns for 20 s dropped every 3 s under a melee fighter. They pile up where the fight is. Space them out and keep them short.
- Adds that come in twos on a timer, from a boss that lasts. They pile up and deal more than the boss. Start with one at a time.
- Knockbacks near a drop, or on adds next to one.
- A sweep or wave longer than the room. It draws the fight past the leash, and the boss resets.
- Waves and cones as the only mechanic. The sim's bot can't dodge them, so the fight can't be tuned unattended. Use one if the idea needs it, and list the boss for a human play.

Numbers to start from: a boss `classification`, `health` 0.5 to 0.7 and `damage` 0.7 to 0.8, at the top level of the dungeon. [tune-fight](../tune-fight/SKILL.md) settles them.

Write each boss in the plan: who it is, where, what it looks like, and each ability and phase with its timing.

## 4. The kit

A dungeon's own abilities and statuses go in one kit in its package, `records/kits/<name>.json`, with `id`, `abilities` and `statuses` lists. Copy the shape of each ability from a stock one that does the same thing: `delvedit unit-choices` lists stock-gameplay's kits and what's in them. Give each ability `params` for its damage and cooldown, so placements and tuning can change them without touching the kit.

Name the abilities for what they do in the fiction: Cut the Ropes, Wade and Mend, Sniff Out. Each one's `description` says what a player sees and what to do about it, in one or two short sentences.

## 5. Make and check them

1. Make each creature with `delvedit creature add`, in the dungeon's package. `speed` must be over 0, so a thing that shouldn't move, such as a lit candle, takes 0.1. A `scale` under 0.5 is ignored: for something smaller, use a smaller body, such as a wyvern at 0.5 for a hatchling dragon.
2. `delvedit creature check $W --packages $P` after each batch.
3. Draw each kind from each side, beside a person: `delvedit picture $W creature:ID --angles 4 --person --out ID.png --packages $P`. Check the livery reads as one band, and that no two kinds are confused at a glance.
4. Run the names through [check-ip](../check-ip/SKILL.md).

## The Toll Span's cast

- **Family**: Hale's men, in black with a mustard band, on the outlaw bodies: collectors, crossbowmen, boom hands, cutpurses, sergeants, a cook, a tally witch, rope cutters and the baron's guard. Stock gnolls, hyenas, rats and a troll's whelps fill the kennel and the den.
- **Tollkeeper Mott**, at the gate, between two windlass towers with a crossbowman on each. Volleys of marked circles, a cudgel swing, and the chain boom sweeping the deck below 50%.
- **Snarl**, in the kennel yard. He marks you, and a hyena comes out of a kennel to chase you. Below 40% every kennel opens.
- **Kragg**, in his flooded den. Every 35 s he wades into the deep pool out of reach while two whelps come at you, and comes back when they're dead. Below 30% he stops wading and fights in a frenzy.
- **Baron Hale**, in his hall over the gorge. He cuts hoist ropes, so loads crash down in marked circles, and now and then one swings across the hall with a gap to step through. Below 50% he calls guards and cuts faster. Below 20% he duels.
