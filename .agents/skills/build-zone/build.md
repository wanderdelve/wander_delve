# Build it

Steps 11 to 13 of [building a zone](SKILL.md). Go hub by hub, in the route's order.

## 11. Hubs

Build each with [make-scene](../make-scene/SKILL.md), from its note:

- a `town`: an inn, a smithy, a market or store, a shrine, houses, and what its trades need
- an `outpost` or `front`: tents or a hall, a palisade, a forge
- a `dwelling`: a house or farm and its yard

**People.** `delvedit npc-plan place $W --id ID --npc KIND --at X,Z --yaw DEG --packages $P` places a planned person with their own id and name.

- Give each 3 to 5 traits, no two people at a hub alike, and a voice in a few words.
- Put them where they'd be: the smith at the forge, the innkeeper behind the bar.

**Services**, set with `delvedit unit change $W --id ID --set JSON --packages $P`:

| For | Set |
|---|---|
| A vendor | `{"vendor": {"sells": ["stock-gameplay:ID"], "repairs": true}}` |
| A vendor asking more for an item | `{"vendor": {"sells": ["stock-gameplay:ID"], "markups": {"stock-gameplay:ID": 3}}}`, 3 times its price |
| A trainer | `{"trains": {"profession": "mining", "upTo": "apprentice"}}` |
| An innkeeper | `{"innkeeper": true, "restArea": "AREA"}` |
| Their words | `{"title": "Smith", "dialogue": "DIALOGUE"}` |

- A vendor at every hub, and one who repairs at least every other hub along the route.
- A profession or two taught at each town and outpost, so the zone teaches them all.
- An innkeeper in the town, and wherever players stay a while. `restArea` is an [area](../edit-world/SKILL.md#areas-and-worn-ground) drawn round the inn. Without one, it's 15 ft round them.
- A graveyard near each hub, off the road: `graveyard add`.
- Someone counts toward the nearest hub whose `reach` they're in, 400 ft unless its pin says.

## 12. Quests

For each, in its line's order:

1. Read its plan, its line, its giver's note, and the lore it touches.
2. Place what it needs, at its level: spawn areas, objects, and people. Pick a creature that fits, or [make one](../make-creature/SKILL.md). Draw any [area](../edit-world/SKILL.md#areas-and-worn-ground) it names.
3. `delvedit quest-plan make $W --id ID` makes the quest with its plan's id, so they stay linked.
4. Give it objectives, text and rewards with `quest add-objective`, `put-objective` and `change`.
5. `delvedit quest show $W --id ID --packages $P` says what it pays and what's wrong with it. Leave nothing wrong.
6. Check with `walk` that its places can be reached from the hub.

An objective is one of these:

```json
{"id": "dead", "kill": "stock-gameplay:zombie", "count": 6, "area": "area0001", "mapAreas": ["area0001"]}
{"id": "iron", "bring": "ITEM", "count": 6, "drops": [{"pool": "carts", "chance": 1, "time": 2}], "mapAreas": ["pool:carts"]}
{"id": "hale", "talk": "NPC", "text": "Report to Captain Hale"}
{"id": "wreck", "use": "OBJECT", "time": 2, "text": "The old wreck", "doneText": "What they find there."}
{"id": "nests", "act": [{"item": "ITEM", "pool": "nests"}], "count": 5, "text": "Nests burned"}
```

**Text.** An `offer` in the giver's voice, a one-sentence `summary` that says what to do, a `waiting` line and a `done`, written by [write-prose](../write-prose/SKILL.md) and checked with its `check.py`. Where a quest opens one from someone else, its `done` sends you to them, by name and place: "Aubin wants a word. He's down at the jetty." `review` lists the ones that don't.

**Rewards.** `review` lists the gear slots and types no quest in the zone gives. Fill those, at the quest's level. The end of a line and about every third quest give gear.

A plan that doesn't work gets changed to one that does, in the same place in its line. One that can't be built stays a plan, and goes in the log with why.

## 13. Dialogue

Write it after the quests, so people can mention them.

1. Read the NPC's note, their people's lore, and every line already written for them, their quests' text included.
2. `dialogue add`, then `change-line`, `add-line` and `add-choice`. Most people need a greeting and a line or two, and a line about each of their quests where it fits. Write them by [write-prose](../write-prose/SKILL.md).
3. Where a quest changes what they say, use `dialogue opening --line KEY --when '{"finished": ["QUEST"]}'`. A `when` takes `finished`, `notFinished`, `inLog` and `notInLog`.
4. A choice's `--to` can be another line, or `do:vendor`, `do:train`, `do:home`, `do:mail` or `do:close`.
5. Point the NPC at it with `unit change`.

Keep to their voice: how long their sentences are, the words they use, what they'd never say. Then read the hub's people side by side, and rewrite any two that sound alike.
