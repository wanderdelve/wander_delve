---
name: world-lore
description: Build up a World's lore with its author, the tone, cosmos, eras, peoples and powers first, then what a zone about to be built needs, one question at a time, written as draft entries with delvedit. Use when an author wants to make or grow a World's lore, or when it's too thin to plan a zone from.
---

# Build a World's lore

Lore is entries, each a page of Markdown with a slug. Ask one question at a time, and use the answer before asking the next. "You pick" is a fine answer: pick, say what you picked, and go on.

```sh
delvedit lore search $W                              # all of it, or add words
delvedit lore show $W --id old-tollhouse             # the entry, what links to it, and broken links
delvedit lore add $W --id old-tollhouse --fields '{"name": "The old tollhouse", "type": "place", "summary": "...", "text": "..."}'
delvedit lore change $W --id old-tollhouse --fields '{"status": "canon"}'
```

Types are `people`, `faction`, `figure`, `place`, `event`, `creature`, `item`, `belief`, `language` and `topic`. Link entries with `[[slug]]`.

## How to work

- **A light frame first.** A few lines for each fundamental before detail anywhere. Then go deep only where players will go soon.
- **Deepen before adding.** Search for an entry to extend, with `--status any`, before you make one.
- **Leave blanks on purpose.** What the author doesn't know yet is an open question in the entry.
- **Players have to meet it.** For each entry, ask where.
- **Follow the game's rules.** Players never take sides against each other. Every conflict is one they take on together, against monsters, villains or impostors.
- **Two to four powers** whose goals clash make more play than a dozen vague ones.
- New entries are drafts. The author makes one canon.
- Run names through [check-ip](../check-ip/SKILL.md).

## 1. Read first

Say in a few lines what's there and what's canon, which fundamentals are missing or thin, and which links lead nowhere. `delvedit check ready $W` lists those.

## 2. The fundamentals

In turn, skipping what's settled:

1. **The palette.** The tone, touchstones in the author's words, and what's in the world and what isn't. One `topic` entry.
2. **The cosmos.** Gods or none, where magic comes from, what death is, what lies beyond.
3. **The eras.** 3 to 5 ages, each ended by something that left a mark. `event` entries.
4. **Peoples and powers.** What each wants, what's in the way, and who they clash with.

Then, as zones need them: ruins and layers of history, why each creature is where it is, and the beliefs that shape shrines and how people talk. Languages, calendars and family trees wait until a zone needs one.

## 3. Zoom in

For a zone about to be built, ask about its history, its peoples and its troubles now, and write them as entries about that place. [build-zone](../build-zone/SKILL.md) comes here when there's too little to work from.

## Every entry

End its text with two parts:

```markdown
## Where players meet it

The ruined tollhouse on the Lakeford road, and Hollis's stories at the inn.

## Open questions

- Who burned the tollhouse?
```

An entry players meet nowhere is one to cut, or to place. Once something in the World shows it, link them: `delvedit lore link $W --land KEY --kind quests --id QUEST --entry SLUG`. Kinds are `items`, `objects`, `locations`, `quests` and `spawns`, and items take no `--land`.

After each step, read back what you wrote in a few lines, with what's open, and ask whether to go on.
