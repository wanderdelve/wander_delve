---
name: build-wing
description: Build one wing of a dungeon from its plan, all the way to done, with its ground, structures, furniture, props, closed edges, masses, groups, pulls and boss, then check it, render it and fix what the renders show. Use for each wing in turn once a dungeon's layout and cast are planned, or when build-dungeon calls for a wing.
---

# Build a wing

Build one wing completely before starting the next: furnished, edges closed, pulls placed, boss in, checked and rendered. Rough bits left "for later" pile up.

Read the wing in the plan first: its kind, size, what's in it, its ways in and out, its pulls and its boss. [edit-world](../edit-world/SKILL.md) has the commands. Commit the package before each step, so a bad one can be undone.

Work in `delvedit run` files made by short Python scripts, one per step, kept beside the plan. They're quick to change and run again.

## 1. Ground

The first wing shapes the whole site's big lines: rims, gorge, river, hills, with [landform](../landform/SKILL.md). Each wing then shapes its own part.

- Draw natural edges as a base line plus two slow wobbles, such as `1758 + 18 sin(z/95) + 9 sin(z/31 + 1)`, each edge with its own.
- Water: [edit-world](../edit-world/SKILL.md)'s Water section on the surface, pools in a cave ([build-caves](../build-caves/SKILL.md)).
- Roads keep to a 0.15 grade.
- After reshaping, put portals back on the ground with `portal change --at`.
- Keep the ground at a cave's mouth at the mouth's own height. A terrace lower than the mouth leaves a gap, which `caveDress` fills with a crag of rock.
- Paint the surface's biomes ([edit-world](../edit-world/SKILL.md)), then `fill` round the wing's camps and yards, not over them. Ground with no biome takes its climate's.

Render the ground from above and from the route before building on it.

## 2. Read what the theme offers

List the theme's whole object collection and its structure plans before you build. Stock often has more than you'd guess. Note what's missing, and make dungeon-local object kinds for those from a few boxes ([make-structure](../make-structure/SKILL.md)).

## 3. Structures and floors

- Buildings and halls are structure plans ([make-structure](../make-structure/SKILL.md)). Draw each plan once, and place it as often as the wing needs it.
- Decks, walkways and yards over nothing are floor slabs: `slab draw`, at most 16 ft thick. Piers, arches and tall supports are object kinds.
- A building over a drop takes `"foundation": "none"`. A building on a slab stands 0.25 ft over it.
- A climb is a switchback stair structure, a ladder, or a lift placed with `object place --reach`.
- A cave wing follows [build-caves](../build-caves/SKILL.md).

## 4. Furnish and dress it

No building goes up bare. Furnish each plan once as a template, and place the template. For each room, pick what the people who use it would leave there: a counting room's ledgers and strongbox, a tavern's kegs and tables, a guard room's racks and cots.

Then dress the outside from the theme's collection: clutter along walls, props that tell the story (gibbets at a bandit's gate, bones by a troll's pool), and light along the way on. Leave corners dark.

## 5. Close the edges

- On every raised walkway, deck or ledge, check each edge for a gap: between buildings, at alley ends, where a platform meets a wall. Parapets, rails or buildings close them.
- Where a fight has knockbacks, a drop beside it needs a parapet.
- Where the route leaves a walkway and comes back to it further on, close the part between with a barricade.
- A risky shortcut, such as a jump into a pool, stays open on purpose. Check it lands where the plan says.

## 6. Masses, groups and pulls

1. **Masses**: one per room or space, if the layout didn't add them already. A raised deck is a structure mass with a `--height`. A drift or passage that holds a pull needs a mass of its own, or `check ready` says its group is massless. A mass's `y` is its floor, so it has to reach the lowest floor in it. Change masses with delvedit: one edited by hand leaves its groups stale, and `group change --at` sets them again.
2. **Groups**: one per pull, with `group add --at X,Y,Z --difficulty ... --tags ... --name ...`. Use only the tags from `group tags`. Check every result, since a bad tag fails the group and the units placed in it.
3. **Units**: `unit place` each mob with `--group`, `--y` at its floor's height from `details`, and `--name` for a named one. Then set its `levels` and `classification`: `elite` for a pull's leaders, `normal` for its hangers-on. Count the placements by creature and classification after.
4. **The boss**: placed in its room, with its `spots` for summons and hiding places, and a leash over its room whose `heights` reach below any pool in it.
5. **Stealth seers** where sneaking past everything would be too easy.

Pulls stand 60 ft or more apart, so each can be fought alone. Give a patrol a `--path` along a stretch nothing else covers.

## 7. Check it

```sh
delvedit validate $W --packages $P
delvedit check ready $W --packages $P
delvedit unit check $W --packages $P
delvedit check traps $W --at 800,800 --radius 400 --packages $P
```

Fix every error. For every warning, fix it or say why it's fine.

A cave place `check ready` finds you can't get out of needs a way back up: follow the trap steps in [build-caves](../build-caves/SKILL.md). If a fix moves a problem instead of clearing it, stop fixing. Probe with `check path` until you know why, and only then change the cave.

## 8. Render it

Render the wing as a player walks it: one view at eye height (6 ft) per room, square or landing, facing the way on, and one from straight above. A camera inside a building faces into the room from near its door. A cave wing also takes a `--caves walkable` view from above.

Open every render and look for:

- foundations or supports where none should be
- gaps along edges, and floors that flicker
- bare rooms and empty stretches
- props floating or sunk, and stray humps in the ground
- mobs standing in walls or off their floor
- a way on that isn't clear

Every structural bug in the dungeons so far was caught by a render, not a check. Fix what you find and render again.

## 9. Tune its fights

Run [tune-fight](../tune-fight/SKILL.md) on the wing's boss and its hardest pull, then commit the wing.

## Say what you built

For the wing: what's in it, what you made that stock lacked, what the checks still note and why it's fine, the fights' results, and the renders.
