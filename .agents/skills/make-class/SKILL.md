---
name: make-class
description: Design, build, tune and dress a class or specialization in a package, from its idea and mechanics through its abilities, numbers, visuals and sounds. Use when asked to make or rework a class, to balance one against the targets, or to change how a class or its abilities look, sound or feel.
---

# Make a class

A class is one record in a package, holding its abilities, statuses, specializations, talents and units. Stock ones are in `stock/stock-gameplay`. `schema/class.schema.json` has every field.

It takes several conversations. Settle each stage with the user before the next, and keep a design note of what's decided, what's open and why, outside the package. To tune or dress a class that exists, go straight to stage 5 or 6.

## 1. The idea

Ask one at a time:

1. Who is this, and what does playing it feel like?
2. What one decision does only this class make?
3. How many specializations, and what's each one's role? Characters pick one at level 10.
4. Up to what level should this draft go?

Give facts and trade-offs here, and ideas only when asked.

## 2. Its mechanics

- **Resources:** one to three, each mana, energy, rage or points, and how it's gained and spent.
- **The signature mechanic:** how the idea works, in rules the format can say. When it can't say one, note it and ask. Don't bend the idea to fit.
- **How the specializations differ:** what each one's play turns on. About half of each rotation is abilities they all use.
- **Gear:** its main stats, armor by level, weapons and off-hands.

[Class design](../../../docs/class-design.md) has the rules for its shape, what it brings to a group, crowd control, area damage, threat, stats and talents.

## 3. The abilities

1. Sketch the 3 to 5 abilities each specialization is built on: what each does, its cost and cooldown, and why it's there.
2. Fill in round them with utility, defensives and talents. Talent tiers come every 5 levels from 15, with 3 to 6 in each or none.
3. Lay out what each specialization gets at each level as a table, and set it beside [how many abilities](../../../docs/balance.md#how-many-abilities). Those are counts to aim near, not to match.
4. Run every name and the signature mechanic through [check-ip](../check-ip/SKILL.md). Names are plain, and in the class's voice.

Show the table before you build any of it.

## 4. Build it

```sh
delvedit class add $W --name "Warden" --packages $P
delvedit class add-part $W --id CLASS --list abilities --packages $P        # prints its id
delvedit class put-part $W --id CLASS --list abilities --part "$(cat strike.json)" --packages $P
delvedit class add-talent $W --id CLASS --level 15 --packages $P
delvedit class show $W --id CLASS --packages $P                             # and what's wrong with it
```

- Lists are `abilities`, `statuses`, `units`, `specializations` and `resources`.
- Give amounts that scale with the character, `attackPower`, `spellPower` or `weapon`, not plain numbers.
- Put a `notes` on anything whose reason isn't plain.
- An ability's effects all find who they reach before any lands. One `around` `self` after a move lands where the caster left; use `around` `landing` for where the move ends.

## 5. Tune it

[Balance](../../../docs/balance.md) has the targets. Within 10% is on target. For a quick look at one level:

```sh
delvedit class sim $W --packages $P --ask '{"class": "CLASS", "level": 20, "specialization": "SPEC", "runs": 50}'
```

`CLASS` has its package in front when it's another's, such as `stock-gameplay:warrior`. Run it on a World, which picks a normal melee mob of that level. Name a `creature` to fight another, one whose levels reach the character's, or it fights at its own top level. For every level and every way to play, use the [sweeps](../../class-sweeps.md), which rank each rotation, and the [balance matrix](../../workflows.md#simulating-play), which sets each specialization against its curve. Rotations are in `data/stock-gameplay/rotations`.

1. Fix the rotation first. One that barely beats plain swinging means weak or dear abilities, or a rotation that uses them badly.
2. Change one ability's coefficient at a time, then sim again.
3. Right at one level and off at others means the scaling is wrong. Look at what's granted when, and at resources and passives that grow.
4. Damage taken moves with armor, avoidance and defensive statuses.
5. Keep a short log of each change and what it did.

Stop when each specialization is within 10% at every level you swept. Say which levels, gear and rotations those were.

## 6. Its look and feel

Every look and sound is stock parts, set by parameters and layered, so no ability needs art of its own. Agree on these first, then keep to them:

- **Colours:** the class's two, and one or two for each specialization or school, with a highlight.
- **A motif for each specialization:** a shape or particle it keeps coming back to, at different sizes and speeds.
- **Sound:** a few real materials, such as steel and plate or wood and leaves. Heals are warm and tonal, harm lower and noisier, impacts short and never ringing. Nothing synthesized.
- **Weight:** builders short and light. Finishers and cooldowns big and slow, with more layers, more `shake` and a longer `pause`.

Then for each ability:

- `animation`, by what the body does, and `clipSpeed`, `lunge`, `pause` and `shake` alike within a weight.
- `visuals`, two or three layers: one as it's cast, one in flight if it flies, and one where it lands.
- `sounds`, one for each moment: `cast`, `launch`, `impact`, and a looping `channel`. A little `pitchVariation` keeps repeats from grating.
- `icon`, one that reads at a glance and isn't used twice in a specialization.

Go through a specialization's abilities one after another. Do they read as one class, and can you tell them apart?

## 7. Try it

`validate` the package, and ask the user to play it at its levels. Numbers on target don't make it fun.
