# The story

Steps 6 to 10 of [building a zone](SKILL.md).

## 6. Themes and forces

Read the lore first: `delvedit lore search $W WORDS --status canon`. If it's too thin to build on, do [world-lore](../world-lore/SKILL.md)'s part for this zone.

- Write the zone's `before`, `story` and `mood` in its note. Keep history and peoples in lore entries, linked as `[[slug]]`.
- Give it 3 to 5 forces causing the trouble, such as an incursion, an invasion or a corruption. A force is a standing presence, there before the players came and still there after them. Each has 1 or 2 places it comes from, and strokes from there to what it pushes on:
  ```sh
  delvedit force add $W --zone ZONE --name "The drowned dead" \
    --fields '{"notes": "...", "loci": [[5600,22400]], "strokes": [[[5600,22400],[6900,21800]]]}'
  ```
- Players fight monsters, villains and impostors together. They never take a side between two peoples.
- Wars, politics and movements stay in the background: the lore, and what people grumble about. Quests don't settle them. See [quests and forces](../../../docs/zones.md#quests-and-forces).

## 7. Chains at each force

Plan the zone's chains: for each force, 2 to 4 short chains from different hubs and givers, so players meet it from several sides. Each is a line in the plan, a sentence saying whose trouble it is, what they do about it, and how that one trouble ends. "Farmer Hale's sheep keep going missing by the river: find what's taking them, and drive it off his land."

- Most chains run 2 to 4 quests. A few run 5 to 9, and a zone can have one longer chain, such as one leading to its dungeon.
- A chain ends with its own trouble sorted: the farm cleared, the thief caught, the culprit found. It doesn't end the force, which stays for the next player, camps and all.
- Add chains and single quests that aren't about any force: errands, deliveries, the wildlife, gathering, and people's own troubles. Only about a third of a zone's quests are fights, so it needs plenty of these.
- A chain stays in its zone, or ends at a neighbouring zone's hub when it hands players on.

`delvedit quest-plan add-line $W --zone ZONE --name "Hale's sheep"` prints the line's key. Put the sentence in its `chains` note.

## 8. Levels and route

```sh
delvedit pin change $W --kind hubs --id HUB --fields '{"levels": [4, 6], "goal": 1.5}'
delvedit route set $W --zone ZONE --hub A --hub B --hub C
```

- The route is the hubs in the order the roads reach them.
- The first two or three hubs span 2 or 3 levels, and the rest one each. Together they cover the zone's levels.
- A hub's `goal` is the XP its quests give, in levels: about what it spans, a little less where fights on the way give the rest.
- `review --show` gives each hub's `wanted` quests. Plan a few more, since players who skip fights fall short.

## 9. Planned quests and people

`quest-plan add --line KEY` prints an id. Fill in its note: what you do, why the giver wants it, its level, where, who gives it and takes it back, and what it comes `after`. Add each person with `npc-plan add`, and their `hub`, `traits` and `voice`.

- A hub gives 4 to 12 quests, most often about 6, and the main town 15 to 45.
- Break each chain into its quests, at its hub or the next along the route. Then add single quests from the forces, the land and the hub's people.
- Each step is 1 to 6 actions: go, kill, gather, use, talk, bring back.
- Every quest is given at a hub, or a quest at a hub sends you to its giver.
- Aim for this mix: a third bring what creatures drop, a fifth only talk or send you on, a sixth deliver something, a tenth gather from objects, a tenth kill, and the rest use objects, reach places or use something on creatures.
- Never the same kind three times in a row along a path.
- No escorts, and nothing one group holds while others wait.
- Not every link is a chain. A quest can need two others, or open one at another hub.

Then read the plan at each hub as a player. Several quests should go the same way at once. Fix the ones that send them back and forth.

## 10. Camps and locations

- Pin a camp, with `pin add --kind camps`, for each place the planned quests need, near the hub that sends players there.
- Map the zone, find the large empty stretches, and pin a camp in each, with a side quest at the nearest hub that leads to it.
- Places of interest sit about 300 ft apart.
- **When a new force arrives**, turn the camps in its way over to its creatures rather than adding more, and change the quests that used them.
- Where a camp wants a cave, [build-caves](../build-caves/SKILL.md) makes it.
- Draw a location, with `location add`, round the heart of each part: a hub, a camp's valley, a lake shore, a ruin. Players see its name as they walk in. About 13 to a square mile, most under 57 acres, and about half the land outside all of them.
- Give the zone music, and each hub, wood, shore, lair or ruin that should sound different: `zone change --score stock-audio:open-vale`, `location change --score stock-audio:market-town`, and `--region-score` for the land round a location. A cave's is set by `caveScore`. Nothing plays where nothing names a score. Each score's `assets/scores/<name>.score.json` in stock-audio says what it sounds like. Keep held drones for tense places.
