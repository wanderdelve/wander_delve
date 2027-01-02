# Glossary

## Ground

- **Cell:** 8 ft square, the ground's smallest piece. Its corners have the heights.
- **Square:** 8×8 cells, 64 ft. Biomes are painted on these, and each holds water at one level.
- **Package:** a folder or zip of content: a World, or creatures, objects, sounds and the rest that Worlds use.
- **World:** a package that can be played. **Game:** a World with its players' save.
- **Land:** one open-world map in a package.
- **Biome:** a kind of land, what grows there and how its ground looks. **Climate:** which biome unpainted ground takes, by its slope, height and wetness.
- **Look:** what paint puts on the ground, such as rock or sand.

## Building

- **Slab:** a flat piece placed by hand for a floor, ramp or stairs.
- **Object:** a prop. An **object kind** is what it's a copy of.
- **Structure:** a building or ship drawn as floor plans and placed by reference.
- **Template:** structures, objects and slabs kept together and placed as one, its structures by reference and the rest as copies.
- **Scatter:** the trees and rocks `fill` places, as opposed to what's placed by hand.
- **Road:** a footpath, trail or road, the three kinds. "Road" is also the widest kind.

## Planning a zone

- **Zone:** a named part of a Land, with its own outline. **Location:** a named place in a zone, with a **region** grown round it.
- **Area:** an outline that quests, inns and spawns name by id. Areas can overlap.
- **Hub:** a place where quests are offered: a town, front, outpost or dwelling. **Camp:** an enemy place of interest.
- **Instanced Land:** a Land played only in copies made per party, as a dungeon, with ground of its own.
- **Portal:** a way into a dungeon you walk through, with an end in the world and an end inside.
- **Pin:** a hub, camp or dungeon as marked on the plan.
- **Force:** something at work in a zone that causes its trouble. Not a faction.
- **Faction:** a group players earn standing with. Players never take a side.
- **Breadcrumb:** a quest that sends you to another.
- **Secret:** an object a player finds once, off the ways quests take.

## Designing a dungeon

- **Flow:** a dungeon's design stages (graph, masses, spaces, groups and units) tied to a point in a Land. A Land can hold several, and a flow takes up whatever space its contents do. Whether to instance the Land is a separate choice. The old editor's Flow view of a zone's story is something else.
- **Mass:** a plain box or round a dungeon's space will fill, in a flow. A structure or cave mass has a floor and a ceiling. A surface mass, such as a clearing, is open to the sky and stands on the ground, unless it's lifted to say where the ground is to rise.
- **Graph:** a dungeon's first design stage, its sections, spaces, paths and routes.
- **Section:** a part of a dungeon, holding spaces in order.
- **Space:** a place a group might stand: a room, a clearing, a ledge or a cavern. Not "room", which is a structure's.
- **Path:** what joins two spaces in a graph. **Gated:** a path that starts out not traversable.
- **Route:** a way through a graph that's meant, its spaces in order. A dungeon has no main route unless it has only one.

## Caves

- **Network:** a named set of connected caves.
- **Entrance:** a tube into a hillside. **Mouth:** where it opens through the ground.
- **Cavern:** a big room. **Passage:** what joins two.
- **Join:** a piece you walk through from one network into another, or from a building into one.

## Playing

- **Mob:** a creature in play, any unit that isn't a player or an NPC. **NPC:** a unit that talks, sells or guards.
- **Summon:** a unit an ability brings, which fights on its summoner's side. **Pet:** one that takes orders.
- **Add:** a creature a mob's summon brings into its fight. It goes when its summoner gives up, and is worth nothing unless the summon says `skipRewards: false`.
- **Layer:** a part of a boss's fight that switches on by its mob's level, adding abilities, tactics and phases to its base kit.
- **Object (in a fight):** a creature marked `object`, a thing a boss brings such as a totem or a crystal, which never moves or swings. Not a placed object, which is a prop.
- **Spot family:** a boss room's `edge-1`, `edge-2` and on, or `far-1` and on, which a summon or phase names as `edge` or `far`.
- **Kit:** a named set of abilities any creature can pick from.
- **Innkeeper:** an NPC a character can make their home. **Rest area:** where resting counts round one.
- **Graveyard:** where a character goes as a **ghost** after **releasing** their body.
- **Effect area:** the ground an ability covers.
- **Token:** the signed credential for entering the game.

## Creature names

Endings carry meaning:

- **-shaug:** from the abyss.
- **-ite:** from an elemental plane.
- **-kin:** a thinking creature like an animal, such as boarkin. Peoples with their own names take it as an insult.
- **Aberrant:** from the far beyond. It's a category with no ending, as undead and beasts are.

Names from myth and folklore stay as they are.

## Words we avoid

| Avoid | Use |
| --- | --- |
| the name of another game | the rule itself |
| ticket | token |
| yards | feet, for every distance and speed |
| horde, for orcs and their kind | savage, as a group. Orc is fine |
| zone or area, for what an ability covers | effect area |
