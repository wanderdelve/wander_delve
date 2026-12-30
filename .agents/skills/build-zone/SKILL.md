---
name: build-zone
description: Plan, build, fill and check a zone players level in, from an empty outline to finished quests, with delvedit. Work beside an author who makes the creative calls, or build it alone between two conversations. Use when asked to make, build or carry on a zone, for help with any part of one (its themes, land, hubs, camps, quests, dialogue, wildlife or gathering), to add a hub to land already built, or to check a zone over.
---

# Build a zone

A zone goes through 17 steps in four parts. Plan in rough strokes first, and place and write the details later, so the early steps stay quick to change.

| Part | Steps |
|---|---|
| [Land](land.md) | 1 outline, 2 parts and hub spots, 3 ground and water, 4 biomes, 5 hubs and roads |
| [Story](story.md) | 6 themes and forces, 7 chains at each force, 8 levels and route, 9 planned quests and people, 10 camps and locations |
| [Build](build.md) | 11 hubs, 12 quests, 13 dialogue |
| [Fill](fill.md) | 14 camps, 15 rare, landmarks and secrets, 16 wildlife, 17 gathering and trainers |

Read the part you're on. [edit-world](../edit-world/SKILL.md) has the commands and how to work safely, and [zone sizes](../../../docs/zones.md) the numbers to aim for.

## Two ways to work

Ask which the author wants, unless they've said.

### Beside the author

They make the creative calls. You ask, suggest, draft, check, and write what they agree to.

- Ask one question at a time.
- When something's missing, say so and ask. Don't fill it in yourself.
- When you suggest, give 3 to 5 options, each with a line on why it fits: the themes, the lore, the neighbours or the numbers.
- Write down what's agreed as it's agreed, in their words, and read it back.
- At the end of a step, say in a few lines what's settled, what's open and what's next.

### Alone

You decide everything, between two conversations.

1. **The interview.** Ask one at a time, and "you pick" is a fine answer: where the zone goes and its size, its levels, what's past each edge and where the roads come in, what it was before and what's going on now, the 3 to 5 forces at work, and any chains they already have in mind. Read the lore and the neighbours first, so you can say what's already known.
2. **Steps 1 to 10.**
3. **The planning review.** Send the plan map, and walk through the parts, hubs, levels, route, forces, chains and camps. List the choices you weren't sure of, and the spots you couldn't fix. Change what they ask before going on.
4. **Steps 11 to 17**, then check it over.
5. **The walkthrough list.** End with what the author should look at: choices to review, odd spots, secrets, and dialogue to read by NPC.

Keep a build log of the choices you weren't sure of: the step, where, the options, what you picked and why. It goes outside the package, since the package's notes say what the zone is, not how it was made. Stop early only for something costly to undo, or something the tools can't do.

## Every step

- Start by reading where the zone stands:
  ```sh
  delvedit map $W --plan --zone ZONE --out plan.png
  delvedit note list $W --zone ZONE --pending
  delvedit quest-plan list $W --zone ZONE
  delvedit npc-plan list $W --zone ZONE
  delvedit review $W --zone ZONE --show --packages $P
  ```
- Script each step whole. Work out everything it changes first, such as a hub's people or a quest with its spawn area, items and text, then write the changes as one `run` list ([edit-world](../edit-world/SKILL.md#change-several-things-at-once)) and run it at once. Check after the list, not after each change, and fix what failed in a second list. Keep the lists outside the package, beside the build log, so a step can be read again or run again.
- Put decisions in the notes, so a later session can carry on from them.
- Run new names through [check-ip](../check-ip/SKILL.md), and follow canon lore ([world-lore](../world-lore/SKILL.md)).
- Commit at the end of each step.

## Notes

`delvedit note change $W --id KIND/KEY --fields JSON` writes a note. The key is the thing's id.

| Note | Fields worth filling |
|---|---|
| `zones/<zone>` | `before`, `story`, `mood`, `themes`, `parts`, `barriers`, `progression` |
| `hubs/<hub>` | `what`, `site`, `situation`, `people`, `scene`, `breadcrumbs` |
| `camps/<camp>` | `levels`, `why`, `quests`, `site`, `scene` |
| `caves/<network>` | `levels`, `what`, `quests`, `inside` |
| `chains/<line>` | `summary` |
| `quests/<quest>` | `summary`, `objectives`, `why`, `level`, `areas`, `giver`, `handIn`, `after` |
| `npcs/<npc>` | `hub`, `traits`, `voice`, `notes` |

Every value is text or a list of text, so a level is `"6"`, in quotes.

## Add a hub to land that's built

Do the steps for that hub alone, in this order:

1. Find where one's missing: a wide gap between hubs, or a level none covers. `zone check` gives the widest gap.
2. Pick a spot by [the rules for hub spots](land.md#2-parts-and-hub-spots), on ground that already suits it.
3. Pin it, and run `delvedit check hubs $W --zone ZONE`. It checks every pair, both ways.
4. Where it can see another hub, raise a hill or a headland between them, or move the new one. Never move the land under a hub that's built.
5. Join it to the roads, put it on the route with `route put`, and give it levels and a goal.
6. Then its quests, buildings, people and dialogue.

## Check it over

```sh
delvedit validate $W --packages $P
delvedit check ready $W --packages $P
delvedit zone check $W --id ZONE
delvedit zone strays $W
delvedit review $W --zone ZONE --packages $P
delvedit review $W --zone ZONE --show --packages $P
delvedit review $W --zone ZONE --professions --packages $P
delvedit check hubs $W --zone ZONE
delvedit check traps $W --zone ZONE --packages $P
delvedit unit check $W --packages $P
delvedit finds list $W --zone ZONE
```

`review` says what to do about each problem. Read its `--show` list too, since it doesn't call these problems:

- a hub with no vendor, or no vendor along the way who repairs
- a profession no hub trains

Then check what no command does:

- every planned quest has its quest, or you've dropped it
- each hub's quests can be walked to from it, with `walk`
- the numbers outside [zone sizes](../../../docs/zones.md) are so on purpose. They're where most zones fall, not rules

List what's off, worst first, with where it is and which step fixes it. Beside an author, fix only what they ask for.

Then the zone needs playing: walk the route from the first hub at its level, and read every line of dialogue. That's the author's to do, so say so.
