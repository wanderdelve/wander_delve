---
name: dungeon-layout
description: Turn a dungeon's outline (its theme, wings and bosses) into a layout on one real-feeling site, with a route of wings that differ, bent sight lines, a loop, an optional wing and a risky shortcut, written as a plan before anything is built. Use when laying out a new dungeon, alone or with an author, or when build-dungeon calls for its layout.
---

# Lay out a dungeon

The layout is a plan file, written before anything goes on the Land. Every later step reads from it: [dungeon-cast](../dungeon-cast/SKILL.md) fills its wings with people, [build-wing](../build-wing/SKILL.md) builds them, and [tune-fight](../tune-fight/SKILL.md) tunes their fights.

Most of a good layout's character comes from real places, not from invention. Research first, then fit what you found onto one site.

## What you start from

An outline: a theme, a list of wings and bosses, and a line about each. Anything it leaves out, you decide. With an author, ask each open choice one at a time. Alone, pick the simplest choice that fits the outline, and list it under "Choices I made" in the plan.

## 1. Place it in the ladder

Read the World's other dungeons: their levels, their size and what they're about. A new one overlaps its neighbours' levels by a level or two, and its size is close to theirs. A solo dungeon of four bosses is about 1,200 ft across, with 4 to 6 wings and 3 to 5 pulls in each.

Check that its theme doesn't repeat a neighbour's. A bandit bridge next to a bandit camp needs a different cast or a different twist.

## 2. Research the real thing

Look up three to six real examples of what the theme is, and note their physical parts and their oddities, with real numbers. For a bridge-town: houses on piers over a 12 ft lane, shops jutting out on struts, a prison inside an arch, a chain across a channel raised by windlass towers. For a flooded mine: adits, winding engines, ore chutes, drainage levels, a collapse.

Each part is a candidate wing or set piece. Write the list in the plan under "What the real thing looks like".

## 3. One site that holds them all

Pick one geography, with real proportions, that fits every part you want: a gorge 500 ft across and 120 ft deep crossed by a bridge, a hillside quarry cut in terraces, a sunken keep in a marsh. Give its height range and its main lines in feet.

The site's own limits close the map: gorge walls, a cliff, a broken-off end, deep water. Avoid invisible walls.

An instanced Land comes with a shape to start from (`land instanced --shape flat|rolling|basin|gorge`, in [edit-world](../edit-world/SKILL.md)). Pick the nearest, and reshape it with [landform](../landform/SKILL.md).

## 4. A route of wings, each a different kind of space

Walk the site in the order a visitor would, and cut the walk into 4 to 6 wings. Give each wing a kind of space:

| Kind | Examples |
|---|---|
| open | an approach road, a yard, a square, a shore |
| chokepoint | a gate, a bridgehead, a breach |
| narrow | a lane, a gallery, a ledge path |
| vertical | a scaffold down, a shaft, a tower stair, a lift |
| cave | a den, a flooded grotto, a mine's drifts |
| hall | a great room, a chapel, a throne room |

Alternate them: open then tight, level then vertical. No two wings in a row are the same kind.

For each wing, write: its name, its kind, how big it is, what's in it, where you come in and leave, and its boss if it has one. A wing that's a cave or a mine follows [build-caves](../build-caves/SKILL.md)'s layout rules too.

## 5. Bend the sight lines

No long straight shows end to end. Put a bend, a square, a building or a rise in every straight over about 150 ft. Bends in a row of objects or structures go in 5.625° steps, so make a bend 11.25° or 22.5°.

## 6. Loop back, don't retrace

The route is a line or a loop, never an out-and-back. After a dead end, such as a climb down to a cave, the way on comes out ahead of where you went in: a lift up further along, a tunnel to the next wing, a stair out the far side.

Then close the stretch it skips. Where the route leaves a walkway and comes back to it further on, a barricade closes the part between, or players walk round the wing.

## 7. One optional wing and one risky shortcut

- **An optional wing** off the route, with an optional boss. Players can skip it, and the rest doesn't need it.
- **A risky shortcut**: a faster way that costs something. A jump into a deep pool that lands you beside a waiting pull. A crumbling ledge past a patrol. Make sure it's really faster, and that its cost is a fight, not a trap you can't get out of.

## 8. A boss at the end of each wing, fighting with its space

Each boss's mechanics come from where it stands: towers for crossbowmen to shoot from, kennels for hounds to come out of, a deep pool to hide in, ropes and loads to cut. Note in the plan what each boss's space offers. [dungeon-cast](../dungeon-cast/SKILL.md) writes the boss itself, after the wing is settled.

Give each boss room: 60 to 120 ft across, with nothing it can knock you off, or parapets where there's a drop.

## 9. Test the risky piece first

Name the one part the game might not support, such as a walkable deck 140 ft over a gorge, a lift, a flooded room or mobs climbing a scaffold. Before the real build, try it in a scratch package: build the least that shows it works, place a mob past it, and run `check ready`. If it fails, change the layout now, not after the wings are built.

## 10. Write the plan

One markdown file, with these sections, in order:

1. **Title and summary**: the name, the levels, the party size, and its neighbours.
2. **What the real thing looks like**: the research, with numbers.
3. **The site**: its geography and size.
4. **The layout**: each wing in route order, as above, with its kind and boss.
5. **Trash roster** and **Bosses**: left for [dungeon-cast](../dungeon-cast/SKILL.md).
6. **Risks to check first**: the risky piece, and what the test found.
7. **Choices I made**: each open choice and what you picked, so the author can change it later.

Draw the plan on the Land too: a mass for each room or space, named for it, with `mass add --type structure|cave|surface` ([edit-world](../edit-world/SKILL.md)). Masses are where groups go, and `mass overview --out FOLDER` draws them from above to check the route. A raised deck or platform is a structure mass with a `--height`.

## A worked example: the Toll Span

The outline: "A bandit baron's toll bridge over a gorge. Four bosses: his tollkeeper at the gate, a gnoll packleader in the kennels, a troll under the bridge, and the baron in his hall. Levels 11 to 13."

- **Research**: a medieval city bridge with houses on 19 piers over a 12 ft lane; shops on struts; a prison in a gorge bridge's arch; chain booms raised by windlass towers.
- **Site**: a gorge running north to south, 500 ft across and 120 ft deep, with a shallow rocky river and a cave in its east wall. A five-pier bridge crosses it west to east, bending 11.25° at its middle pier. Its east end is broken off, which closes the map.
- **Wings**:
  1. The approach (open): a switchback road down the west rim to the bridgehead.
  2. The Lower Gate (chokepoint): the gatehouse, the toll booths and the chain boom. The tollkeeper stands between two windlass towers, with a crossbowman on each.
  3. Pier Town (narrow): a 14 ft lane between houses, with a tavern and a counting house, opening onto a square at the bend. The kennel yard is the optional wing off it.
  4. The Underspan (vertical, then cave): a scaffold stair down the middle pier, 130 ft in seven flights, then the gorge floor to the troll's flooded den.
  5. The Keystone (hall): a basket lift back up to the fourth pier, ahead of the bend, and the baron's hall, open to the gorge on both sides.
- **Loop**: down the scaffold at the middle pier, up the lift at the fourth. A cart barricade closes the deck between them.
- **Shortcut**: jumping from the deck into a deep pool skips the scaffold, and a pull waits beside each pool.
- **Risky piece**: a walkable deck over a 500 ft gap. A test with a bare deck and one pier showed walkers, mobs and falls all behave.
- **Choices made with the author**: the levels, a shallow river with a few deep pools, and the kennel yard as a side wing.
