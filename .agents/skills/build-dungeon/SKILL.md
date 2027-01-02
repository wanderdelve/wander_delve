---
name: build-dungeon
description: Build a whole dungeon alone from a short outline, after a short interview for its concept and themes, by running the dungeon skills in order (layout, cast, each wing, tuning and finish) and ending with a report for the author. Use when asked to make, build or generate a dungeon, from an outline or a one-line idea, or to carry on one built this way.
---

# Build a dungeon

A short interview, then the whole build alone, then a report. The author isn't there between the interview and the report, so every choice is yours. Pick the simplest one that fits the outline, write it down, and go on.

| Step | Skill |
|---|---|
| 1. The interview | this one |
| 2. Set up the package | this one |
| 3. The layout and the risky piece | [dungeon-layout](../dungeon-layout/SKILL.md) |
| 4. The cast: family and trash | [dungeon-cast](../dungeon-cast/SKILL.md) |
| 5. Each wing in route order, with its boss | [build-wing](../build-wing/SKILL.md), then [dungeon-cast](../dungeon-cast/SKILL.md) for the boss and [tune-fight](../tune-fight/SKILL.md) |
| 6. The finish and the report | [finish-dungeon](../finish-dungeon/SKILL.md) |

[edit-world](../edit-world/SKILL.md) has the commands and how to work safely. The other world-building skills, [landform](../landform/SKILL.md), [build-caves](../build-caves/SKILL.md), [make-structure](../make-structure/SKILL.md) and [make-creature](../make-creature/SKILL.md), have the detail each step points to.

## 1. The interview

Read the World first: its other dungeons, their levels and themes, and its lore. If a plan already outlines this dungeon, such as a list of the World's next dungeons, read its concept, wings and bosses back and ask only what it leaves open. Otherwise ask, one question at a time, and say what's already known. "You pick" is a fine answer to any of them.

1. **The concept**: what's the place, and what's gone wrong there? One or two lines.
2. **The theme**: what it looks like, and what it's made of.
3. **The wings and bosses**: a line about each, or how many and you pick.
4. **The levels and party size**: or next in the World's ladder.
5. **Anything fixed**: a set piece, a shortcut, a creature, a mechanic they want.

Read the answers back as the outline, in their words, and ask if it's right. Then say you're starting, and don't ask again till the report.

## 2. Set up the package

A dungeon is a package of its own, in the repo where the World's dungeons live, in a `dungeons/NAME` folder.

1. Pull the repo, and make a branch for the build. Never work on main.
2. Make the package and its Land:

```sh
delvedit new dungeons "The Toll Span" --slug toll-span
delvedit depend add $W stock-gameplay --packages $P        # and stock-objects, stock-models, stock-audio, stock-grounds
delvedit land instanced $W "The Toll Span" --size 1400x1400 --levels 11,13 --players 1 --shape gorge --packages $P
```

3. Start the plan file, outside the package: in the project's plans folder if it has one. It holds the outline, every choice, and what was built. The World holds only what things are.
4. Commit.

## 3 to 6. The build

Run the skills in the table, in order. Between them:

- **Commit often**: after each step of a wing, and after each fight is tuned. A bad step is undone with git.
- **Keep the plan current.** Each skill writes its part. Anyone picking the build up reads the plan to see where it stands.
- **Render at every checkpoint** and look at every render. Renders catch what checks miss.
- **Stop for nothing.** When something can't be done as planned, do the nearest thing that can, and note it under "What I couldn't do". When a check won't pass, fix what you can, and note the rest.
- **Don't push, release or file tickets** unless the author said to in the interview. Leave it all on the branch.
- **More than one party size:** build and tune the smallest size first. Then add each bigger one with `dungeon add-size --land KEY --size N --from SMALLEST` and rework every group for it: add units, make some elite, and give each boss a creature of its own for that size. `dungeon tuning --flow ID --size N` points at the groups likely under or over-tuned; check ready fails any group or boss missing from a size. Every unit's numbers are already built for the size, so don't raise them by hand.

Run sims one at a time.

## The end

[finish-dungeon](../finish-dungeon/SKILL.md) writes the report. Send it, with the renders, as the last thing you do. Lead with what needs the author: the fights that need a human play, and the choices you made.
