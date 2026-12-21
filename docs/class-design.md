# Class design

How a class should be built: what its kit does, what it brings to a group, and what keeps its choices real. [balance.md](balance.md) has the numbers it's tuned to, and the [make-class](../.agents/skills/make-class/SKILL.md) skill the steps for building one.

## The aim

Combat follows today's genre conventions: specializations with full kits, rotations on a global cooldown, secondary stats, defensives and cooldowns. Difficulty and time to kill are older and slower:

- Trash is dangerous. A dangerous pack is crowd-controlled and killed in order, not burned down together.
- Crowd control matters, and a group's mix of classes decides what it can control.
- Heals are big against a tank's health, and mana runs out.
- Tanks have to work to hold every mob.

Write every rule below so a player who optimizes at the cap still has real choices.

## Shape

- Three specializations, none weaker for being in a hybrid class. There's no hybrid tax.
- At most three resources.
- Nothing hidden: what changes how an ability works shows on screen, as a status, a glow or a count.
- No burst opener as a spec's central mechanic.
- Kit sizes by level follow [How many abilities](balance.md#how-many-abilities): at 60, about 20 buttons a spec might press in a fight, so they fit the bars a phone shows. What's used out of combat, like a buff picked before the pull or a way to travel, goes on the other bars and doesn't count.
- A class's shared kit is small, about 10 combat buttons every spec uses: a filler, a move, an interrupt, the group buff and cooldown, a defensive. Each spec brings about 10 of its own, and where one does a shared button's job better it takes that button's place (`replaces`) rather than sitting beside it. A spec never carries a shared button it has no use for, like a damage buff on a tank.
- No two buttons do nearly the same job: one ranged pull, one area button, one move, unless the second does something the first can't.
- Each spec's rotation is about half abilities every spec of the class uses.
- Every spec has a defensive, a way to move, and an interrupt where its role wants one.
- The level 1 character comes first: its first fight has to feel like the class.
- No mechanic rewards staying at low health. Pushing players to run low is no fun for their group.
- No long-range teleports or portals. Short hops are fine.

## What a class brings to a group

- **One group buff that players notice.** A buff that's always on fades into the background, so each class's takes a different shape:
  - **An aimed gift:** one ally, cast before the pull and lasting minutes, so nobody picks targets mid-fight. What it gives can change as you fight. The Knight's Accolade gives a short boost each time the Knight changes guard, by the new guard.
  - **A choice by situation:** one of a few buffs, picked for the fight ahead.
  - **One that rides on the class's mechanic,** so how it plays changes what the group gets.
  - **One earned by play,** pulsing out when you land something.
  - A plain stat buff only where none of these fits.
- **No boost makes buffing one role the whole plan,** such as a damage cut big enough that a class's job becomes keeping it on the main tank.
- Copies of a buff don't stack: its status has a `group` of its own, so a unit keeps one however many cast it.
- **One group cooldown,** used for everyone at once rather than reacting to one ally, such as a damage cut. Once there are six classes, at least two share each kind, so no class is the only way to get it. Until then each kind exists in at least one class, and a healer may carry a second. A group speed burst is extra and doesn't count.
- **No resurrection in combat,** from any class. Resurrecting is for after the fight.
- Group roles are in the base kit, never in talents, so no pick costs a class its place.

## Crowd control

- Every class has a main crowd control. It takes an enemy out of the fight for 20 to 30 s, holds one target at a time (`limit: 1`), can be recast, and breaks on damage.
- A class can have a second, narrower one, which is also one at a time.
- Each takes certain creature types, and the classes split them between them, so which classes are in a group decides what it can control.
- Short stuns, fears and roots of 1 to 8 s are tools inside a fight, not crowd control, and need none of this.
- In a dangerous pack, about one mob per player past the tank needs controlling.

## Area damage and cleave

- **Area damage** loses to single-target damage on a 3-mob pack and beats it on 5. It's for swarms of minions, or for double pulls when outgeared.
- **Cleave** hits 2 to 3 targets within about 24 ft of the main one. A chain to nearby targets counts as cleave. It beats single-target on a 3-mob pack, and usually on 2. On 3 it adds under 10% to total damage, so turning it off next to a crowd-controlled mob isn't crippling.
- The sweep ([class-sweeps.md](../.agents/class-sweeps.md)) ranks each spec's `cleave` and `aoe` rotations against its single-target ones on packs of 2, 3 and 5, so these can be checked.
- Both break crowd control. Knowing when to stop is part of playing well.
- Damage over time placed by hand, one global cooldown on one target, counts as single target. A dot is worth only a little more than the filler per global cooldown, so spreading dots by hand over 3 mobs adds about as much as cleave.
- One cast that puts damage on several targets, and a spread or leap to more, counts as area damage.
- Spreads and leaps never land on a crowd-controlled foe.

## Threat and tanks

- **The main target:** a tank never loses it unless out-geared by a full tier. Mobs switch only when someone passes their target's threat by a tenth from melee or three tenths from range. So a tank's threat multiplier sits near the damage specs' lead over it: about 1.1 at 10, 1.2 at 20 and 1.4 at 60.
- **A high-threat opener:** every tank has one, so a damage dealer who opens on cooldowns doesn't pull at equal gear.
- **The other mobs:** keeping them is the tank's job. A tank's threat on each other mob is about 15 to 80% of a damage dealer's single-target threat. That's above what cleave splash makes, and below a damage dealer focusing the wrong mob, which should usually pull.
- **Cleave from 10:** every tank spec has a cleave or area threat tool from the level it specializes.
- **Damage taken is predictable:** a tank's worst 5 s of damage taken is no more than about 1.5 times its average 5 s, and the tanks are within about 15% of each other on it. Every tank comes to about the same net mitigation, by whatever means. A tank that avoids hits, rather than cutting them, smooths what gets through, spreading part of each hit over the next few seconds, so its avoidance doesn't make it spiky.

## Defensives and danger

- Every spec has its own defensives and self-heals, as [How many abilities](balance.md#how-many-abilities) counts.
- Danger comes from the mobs: casters to interrupt, fears, enrages, patrols, and packs that need controlling. It doesn't come from a short kit.

## Healers

- Heals are sized as [balance.md](balance.md) says, against a same-level tank and the pace a healer keeps up with.
- Healing is sized against a tank's worst 5 s as well as its average.

## Stats

- Haste speeds casts, ticks, the global cooldown and energy regen, but not mana regen. A resource's `hasteFactor` can say otherwise, such as 1 for points that refill like energy. It may speed both a spec's actions and its resource. That's evened out by tuning, not by changing what haste does.
- In each spec, no secondary stat is worth more than about 1.5 times another. A class's specs don't all share the same top stat.
- A mastery does something the spec plays around, not just a flat share more.
  - It strengthens the core of the spec's rotation. It should also pay off more for an expert than for lean play, but the core comes first, since lean play is mostly the core rotation.
  - It hooks on something broad: a kind of ability (your bleeds, your heals over time, your rage spenders), a state you keep up, or a condition on the target, such as your burn on it or its health. Not named buttons.
  - It never feeds the spec's main resource by an amount that grows with mastery. That breaks: a button can come to pay for itself.
  - Mastery ramps its number, and mastery gear lands within about 5% of the spec's best stat.
- An ability's level curve multiplies its whole amount, stat coefficients included, so at the cap a curve is the ability's rank. The tooltip shows the result.

## Talents

- Talents are qualitative. A pick is a big change to one ability, or a change to what an ability does. Never a broad "+10% damage".
- Each tier's picks suit different content, such as one target, packs or survival, so the best pick depends on where you're going.
- A tier's picks are sized against each other for each spec, not just overall. Where one spec would have an obvious winner, that spec gets its own version of a pick.
- A utility or movement pick adds no throughput, so it competes on what it's for.
- A pick that suits your gear is fine: a spec can have a build for each secondary stat it rewards.
- Talents and specializations change only in an innkeeper's rest area, so a pick is made for the content ahead, not swapped between pulls.

## Icon colors

An ability's or status's `iconColors` tint its icon, and an ability's button border, so a bar reads at a glance. The stock classes color by what a button is for, and other classes are welcome to follow suit:

| Family | For | Range |
|---|---|---|
| Gold | spenders | `#d8a020` to `#f0d050` |
| Orange-red | burst cooldowns | `#d84020` to `#f08838` |
| Blue | defensives | `#3880e0` to `#70b8f0` |
| Green | heals | `#40b050` to `#a0d848` |
| Violet | crowd control and interrupts | `#8860e0` to `#c888f0` |
| Teal | movement | `#20a898` to `#48d8c8` |

- Fillers and builders stay plain, so the colored buttons stand out.
- A button that fits more than one family takes the first of: defensive, control, movement, heal, burst, spender. A shield that heals is blue, and a shove that stuns is violet.
- A spender that fits another family takes both, in a gradient from that family's color to gold. A defensive spender is blue to gold.
- A button that moves you or an ally more than 10 ft is movement, whatever else it does. A charge that stuns is teal.
- Colors are a family, not one color: pick across the range, so two blue buttons on a bar still look apart. A second color, for a gradient, stays in the same family, except for a spender's gold.
- Keep colors light enough to read on a dark button. Nothing darker than the ranges above.
- A status takes its ability's family: a defensive's buff is blue, a stun's debuff violet.

## Overlays

An overlay is art drawn round your character while a moment the class cares about lasts, with the ability it names glowing on the bar, so you catch it without watching your buttons (a class's `overlays`). The bar glows on its own for a `requires` that opens a window, like a status you hold or a target under some health; an overlay is for the few moments worth a look away from the fight.

- Two or three a spec, no more. More than that and none of them stands out.
- Procs and execute windows first: a status that makes the next press free, faster or harder, or a target low enough for a finisher.
- None for plain cooldowns. A button coming off cooldown already shows on the bar, and an overlay for it trains players to ignore overlays.
- One to a slot, the first listed winning, so list the most urgent first where two share one.
- Pair the slots: the same art mirrored left and right reads as one thing, and different art in the upper and lower slots reads as two.
- Take the colors from the ability or status, as the icon colors above, so the overlay and the glowing button match.
