---
name: write-prose
description: Write what NPCs say: quest offers, summaries, waiting lines and hand-ins, dialogue lines and choices, and what creatures call out. Covers sizes, the shape of each kind of text, and how its sentences are built, with a checker that measures text against them. Use whenever you write or rewrite any of it, in a zone or alone.
---

# Write what NPCs say

People in the world talk in whole, ordinary sentences. Their character shows in what they notice, the words they pick and how they put things, not in clipped or broken rhythm. Write each text in its speaker's voice, from their [note](../build-zone/story.md) and the lore it touches, then check it with `check.py`. A voice is what the player can hear: words, manner and habits that show in the text. Leave out traits that only the speaker would know, such as holding back a name that the player already sees over their head.

## Sizes

| Text | Words | Shape |
|---|---|---|
| `offer` | 60 to 90, never over 511 characters | 2 to 4 paragraphs, split by a blank line |
| `summary` | 12 to 20 | One sentence of instruction |
| `waiting` | 5 to 15 | One sentence, or two |
| `done` | 20 to 45 | One or two paragraphs |
| A dialogue line | 10 to 35 | One to three sentences |
| A choice | 3 to 8 | In the player's voice |
| A callout in a fight or a scene | 3 to 12 | One sentence, often an exclamation |

A paragraph break is `\n\n` in the JSON.

## Sentences

- **Make whole sentences.** Each has a subject and a verb. Don't drop the subject ("Can't read it.") or write a string of noun phrases ("Notches. Rows of them.").
- **Vary their length.** Most run 8 to 16 words. Every offer has at least one sentence of 18 words or more, and one of 7 or fewer. Let the long one carry the situation and the short one land something: a fact, a feeling, a turn. Never put three short sentences in a row, and never write four of the same length.
- **Get length from clauses, not commas.** Join with if, when, because, though, which, who, so or but, or open with "To..." for a purpose. Use about one comma in two sentences. Leave out asides set off by commas (", the town says," ", a good walk up,"). Give each its own sentence, or drop it.
- **Use "and" to join clauses sparingly,** in under a third of sentences.
- **Talk as people talk.** Hedges and courtesies are welcome: "I'm afraid", "Perhaps", "I'd rather", "Would you mind...", "Surely". An ellipsis can trail a voice off now and then.
- **Open sentences in different ways:** with I, you or it, with a name or a thing, with "If" or "When", with a command, or with a word like "Now" or "Still".
- **Spell dialect only for peoples whose lore says they speak it,** and then lightly and the same way each time.

This is too clipped:

> Notches. Rows of them. Carts, maybe. Can't read it. Doesn't matter.

This is clipped too, with commas doing the chopping:

> Notches, rows of them, carts maybe, or days, and I can't read it, though it hardly matters.

This is how it should read:

> These are notches, and there are rows of them. They might count carts, or days, but I can't make any sense of it. Still, fewer robbers on the road is what I asked for.

## Each kind of text

**The offer.** The situation and why it matters to the speaker come first. The ask comes last, as a plain command with the place: where it is from here, by compass and landmark, and a chained route if it's far ("follow the stream north past the mill, then climb west to the ridge"). Name the people and places. Put the world's history in a sentence of why, never a lecture. Use the player's name now and then, in about a quarter of offers. About a third have an exclamation, where the speaker would really raise their voice. A found object's offer describes what the player sees, in the second person.

**The summary.** One sentence that says what to do and who to bring it to, where: "Bring Hob Fairley 6 eels from the ford below his farm." or "Hob Fairley wants you to bring him 6 eels from the ford below his farm."

**Waiting.** What the giver says while you're at it. Most often a question about the task ("Have you found the ledger yet?"). Sometimes a reminder of where to go, or a word about something else entirely, as people do.

**The hand-in (`done`).** Open on a reaction to what's brought, often a question or an exclamation that echoes it ("The lamp! Where did you find it?"). Then say what it means to the speaker, in one to three ordinary sentences. Many end on a turn: a reveal, a complaint or a dry joke. Where it opens a quest from someone else, name them and where they are. A trouble that stays isn't solved: say how it goes on. Nobody moves, leaves or changes job because of a quest, since the world doesn't change for one player: they stay where they stand, and their later lines say how they carry on there.

**Dialogue.** A greeting matches the speaker's work. A guard or a ferryman asks what you want in a few words. An innkeeper welcomes you in a sentence or two. A trainer or a seller says a line about their trade. Anyone with a story says a couple of sentences in character that hint at it. Choices are short, plain questions or answers in the player's voice.

## Check

```sh
python3 -I .agents/skills/write-prose/check.py $W/lands/KEY/records/quests        # every quest there
python3 -I .agents/skills/write-prose/check.py $W/lands/KEY/records/quests --zone ZONE
python3 -I .agents/skills/write-prose/check.py $W/records/dialogues                 # dialogue lines
```

It prints each text out of bounds, then the totals against the target. Fix every text it lists, then read the texts aloud in your head, one speaker at a time. The numbers catch rhythm; only reading catches a wrong voice.
