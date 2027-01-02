---
name: finish-dungeon
description: Finish a dungeon whose wings are built, with a dressing pass over the whole route, a last round of checks and fights, the portal from its World, a full set of renders, and a report of what was built, what was tuned, what was chosen and what needs a human play, ready for the author to release. Use when every wing of a dungeon is built, or when build-dungeon calls for its finish.
---

# Finish a dungeon

Every wing is built by now ([build-wing](../build-wing/SKILL.md)). This pass looks at the dungeon whole, joins it to its World, and writes up what the author needs to review and release it.

## 1. Walk the route

Walk it in [edit-world](../edit-world/SKILL.md)'s renders, from the way in to the last boss, at eye height. Look for what a wing-by-wing build misses:

- the way on unclear where one wing hands over to the next
- two wings in a row that look alike
- long stretches with nothing to look at, or nothing to fight
- the loop and the shortcut working as the plan says
- light: each wing lit the same way throughout, the way on lit, corners dark

Dress what's thin from the theme's collection. Small things matter as much as big ones: clutter along walls, worn hand items, drips and stains.

## 2. Check it all again

```sh
delvedit validate $W --packages $P
delvedit check ready $W --packages $P
delvedit unit check $W --packages $P
delvedit dungeon stages $W --flow ID --packages $P
```

A cave place `check ready` finds you can't get out of needs a way back up: follow the trap steps in [build-caves](../build-caves/SKILL.md). If a fix moves a problem instead of clearing it, stop fixing. Probe with `check path` until you know why, and only then change the cave.

Then run [tune-fight](../tune-fight/SKILL.md) once more on every boss, since later wings can share kit abilities with earlier ones.

## 3. Join it to its World

A dungeon in a package of its own has a portal end on its instanced Land. In the World:

1. `delvedit depend add` the dungeon's package.
2. `portal add` the World's end, near its other dungeons' ways in, named `<package>:<the dungeon's end>`, as the World's other dungeon portals are. [edit-world](../edit-world/SKILL.md) has the other way, open ends joined with `world join add`.
3. `delvedit validate` the World.

Render the World's end, so the author sees where it stands.

## 4. Don't release

Releasing publishes. Leave the package and the World committed on a branch, and say what's ready to release and in what order: the dungeon first, then the World that pins it. The author decides.

## 5. The report

Write it in the plan, under "As built", and send it to the author with the renders. Lead with what needs them:

1. **Needs a human play**: each boss the bot can't judge, and what to watch for.
2. **Choices I made**: each open choice from the outline, and what I picked.
3. **What I couldn't do**: anything the game didn't support, and what I did instead.
4. **The fights**: each boss and hardest pull, with wins, length and health left.
5. **What's built**: each wing in a line or two, with its renders.
6. **New things made**: local object kinds, structure plans, creatures and kit abilities, and anything worth moving to stock.
7. **Ready to release**: the packages and their order.

Keep the report short. The plan holds the detail.
