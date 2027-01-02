# Balance targets

These are the numbers a character should see in a fight, by level and role. Tune classes, creatures and items toward them, and measure with the sims ([workflows](../.agents/workflows.md#simulating-play)). Within about 10% of a target is on target.

## Terms

- **Normal mob:** a creature of normal classification with no health, damage or armor shares of its own, at its level.
- **Typical gear:** a full set of uncommon items at the item level for your level. It carries about 85% of a character's power at 60, a fighter's and a caster's alike, since base stats are small and a caster's weapon gives spell power as a fighter's gives damage.
- **Worn gear:** what a character of a level really wears, which the targets here assume and the damage simulator wears. A new character has only trainee whites, with armor and no stats; uncommons come in a slot at a time from level 2, weapons and the big pieces first, till by 20 it's typical gear. The slots without one hold commons.
- **Kill time:** from the first hit to the mob's death, fighting one same-level normal mob alone.
- **Health per kill:** the share of your maximum health that fight costs you.
- **Time to live:** how long a same-level normal mob takes to kill you if you don't fight back or heal. It's the kill time divided by the health per kill.
- **Damage a second:** what lands on the mob, after its armor, in a fight that long.

## The base line

A character with no specialization, fighting alone in its starting gear, should see these. Tanks and healers fighting alone kill at this pace too.

| Level | Mob health | Kill time | Damage a second | Health per kill | Time to live |
|---|---|---|---|---|---|
| 1 | 42 | 5.6 s | 7.5 | 6% | 93 s |
| 2 | 55 | 6.3 s | 8.7 | 8% | 82 s |
| 3 | 71 | 7.3 s | 9.7 | 9% | 78 s |
| 4 | 86 | 8.3 s | 10.4 | 11% | 75 s |
| 5 | 102 | 9.3 s | 11.0 | 13% | 73 s |
| 6 | 120 | 10.0 s | 12.0 | 14% | 70 s |
| 8 | 156 | 11.6 s | 13.4 | 18% | 66 s |
| 10 | 198 | 13.5 s | 14.7 | 21% | 64 s |
| 12 | 247 | 14.7 s | 16.8 | 22% | 66 s |
| 14 | 300 | 15.6 s | 19.2 | 23% | 67 s |
| 16 | 356 | 15.9 s | 22.4 | 25% | 65 s |
| 18 | 417 | 16.9 s | 24.7 | 26% | 66 s |
| 20 | 484 | 17.9 s | 27.0 | 27% | 66 s |
| 25 | 699 | 18.4 s | 38.0 | 28% | 65 s |
| 30 | 955 | 18.9 s | 50.5 | 30% | 63 s |
| 40 | 1524 | 19.9 s | 76.6 | 30% | 66 s |
| 50 | 2215 | 20.9 s | 106.0 | 30% | 70 s |
| 60 | 3052 | 21.9 s | 139.4 | 30% | 73 s |

Between the rows, go in a straight line. Past 60 the base line goes on as it went near 60: damage a second grows 3% a level, kill time 0.1 s and time to live 0.3 s, and mob health is the two multiplied, so at 70 it's 22.9 s, 187 a second and 76 s. The game server has this table too (`wanderdelve_rules::combat::base_line`), so change both together. These targets are for fighting alone. Dungeons and parties will get their own.

## Specializations

Measure each specialization in the gear it holds until it has its own, which its abilities' `wielding` and its `offhands` decide.

- **Damage:** kills 1.10 times as fast as the base line at level 10, 1.20 times at 20 and 1.40 times at 60, in a straight line between. It takes the base line's damage, so its health per kill drops by the same share.
- **Tank:** kills at the base line's pace, takes 0.62 times the damage and has 1.1 times the health. So it loses 0.56 times the health per kill, and lives 1.77 times as long. A tank's kit fills in over its first levels, so at 10, when it takes its specialization, it loses 0.68 times the health per kill, easing in a straight line to 0.56 at 15. The taken share counts what a tank does to cut damage in a fight, like a finisher that braces it, averaged over the fight. Cooldowns with long waits, like one that halves damage for a few seconds every few minutes, don't count toward it.
- **Healer:** kills at the base line's pace and takes its damage.

Heals are sized against the health of a tank of the same level in typical gear:

- **Main heal:** a cast of 2.5 to 3 s that heals about 40% of the tank's health from level 20, and about 30% before. Healers can differ by about a third either way, the bigger heals slower.
- **Quick heal:** a cast of 1.5 s that heals about half as much as the main heal, for about 25% more resource per point healed.
- **A full bar:** spent on main heals, it heals 3.5 times the tank's health, counting what regenerates as you cast. Casting main heals without a break empties it in about 30 s.
- **Pace:** one healer casting main heals keeps up with about two same-level elites built for a group hitting the tank, and one such elite kills an unhealed tank in about 20 s. An elite is sized for the group it's built for (`groupSize`): alone, 1.25 times a normal mob's health and damage, for a dungeon for one's pulls of two or three, which end with a damage spec at a quarter to half its health; a solo pull (`soloPull` on its placement), such as a field elite or a dungeon's miniboss, has twice that and is half again as big; from 2 players, with a healer there, 5 times the damage, and health growing a little under one for one with each player, to 9 times for 5. Dungeons will get their own targets; this is what they should come to.
- **Refilling:** out of combat, an empty bar fills in about 50 s.

## Bosses

A boss's fight lasts about as long at every level as it does at 35. Its health is a normal mob's, times what its group's size gives a boss (6 times alone), times its own `health`, times a scale: the base line's kill time at 35 over its kill time at the boss's level. So a boss's `health` is set for level 35, and holds its fight's length everywhere else.

| Level | 10 and below | 15 | 20 | 25 | 30 | 35 | 40 | 50 | 60 | 70 |
|---|---|---|---|---|---|---|---|---|---|---|
| Scale | 1.44 | 1.23 | 1.08 | 1.05 | 1.03 | 1 | 0.97 | 0.93 | 0.89 | 0.85 |

- Below 10 it holds at 10's, since dungeons start at 10. Past 60 it goes on falling as the base line goes on.
- It's for creatures classed `boss`: a boss, its partners classed `boss`, and summons sized as a share of a boss's health. Elites and normal mobs, a boss's adds among them, follow the base line's growing kill time.
- A boss's damage isn't scaled. It kills a player in a normal mob's time to live at every level, so health lost holds nearly flat as the fight's length does.
- The game server works it out in `wanderdelve_rules::combat::boss_health_scale`, from the base line, so it changes when the base line does.

## Level gaps

A mob above or below your level changes these numbers by the multipliers below, for every role. Lower levels feel gaps more, since each level is a bigger step there.

| Mob's level | Kill time, levels 1 to 14 | Damage taken | Health per kill | Kill time, 15 and up | Damage taken | Health per kill |
|---|---|---|---|---|---|---|
| 5 below | 0.39 | 0.37 | 0.14 | 0.60 | 0.69 | 0.42 |
| 3 below | 0.58 | 0.64 | 0.37 | 0.74 | 0.81 | 0.60 |
| 2 below | 0.70 | 0.76 | 0.53 | 0.82 | 0.87 | 0.71 |
| 1 below | 0.84 | 0.89 | 0.74 | 0.90 | 0.93 | 0.84 |
| same | 1 | 1 | 1 | 1 | 1 | 1 |
| 1 above | 1.21 | 1.15 | 1.40 | 1.13 | 1.06 | 1.20 |
| 2 above | 1.47 | 1.34 | 1.96 | 1.32 | 1.13 | 1.49 |
| 3 above | 1.86 | 1.61 | 2.99 | 1.62 | 1.28 | 2.07 |
| 4 above | 2.27 | 1.89 | 4.29 | 1.92 | 1.42 | 2.74 |
| 5 above | 2.79 | 2.18 | 6.08 | 2.30 | 1.57 | 3.60 |

So a mob three levels up costs a character with no specialization at level 20 about 56% of its health, and one five levels up kills it unless it heals.

## How many abilities

A specialization's kit grows about like this. Count the abilities a character of that spec might press in a fight at that level, the ones its talents grant included, and its class's shared abilities it uses. Count each passive as nothing, and what's only used out of combat (a buff picked before the pull, a way to travel) as nothing: those go on the other bars. These are typical counts to aim near, not numbers to match: a class can run a few over or under in any column when its idea calls for it. At 60 the whole fits the 20 or so bar slots a phone shows that aren't for talking, looting and the like.

| Level | In a fight | Main kit | Cooldowns | Combat utility |
|---|---|---|---|---|
| 1 | 2 | 2 | 0 | 0 |
| 5 | 4 | 3 | 0 | 1 |
| 10 | 7 | 4 | 2 | 1 |
| 15 | 9 | 5 | 2 | 2 |
| 20 | 12 | 6 | 3 | 3 |
| 30 | 15 | 7 | 5 | 3 |
| 40 | 17 | 8 | 6 | 3 |
| 50 | 19 | 8 | 7 | 4 |
| 60 | 20 | 8 | 8 | 4 |

- **Main kit:** what it presses again and again in a fight: builders, spenders, damage over time, a healer's heals, and the short defensives it uses most fights, about 8 to 12.
- **Cooldowns:** what it waits a minute or more for: its burst, its big defensives, the group cooldown, about 8 at 60.
- **Combat utility:** an interrupt, a move, a stun or a snare, a taunt for a tank.

Of the 20, about 10 are the class's, shared by its specs, and about 10 the spec's own ([class design](class-design.md#shape)).

Early levels add an ability every level or two, so a new character learns its kit one piece at a time. Later levels add fewer, and talents add more of the rest, so two characters of the same spec can differ.

## Gear and power scaling

Rules first: they're how the game should feel, and every number below serves them and stays tunable. Curves should trend along the targets, not match them point for point.

### Rules

1. **Tiers gate.** Each gear tier feels out of reach until you're at least partly geared from the tier before.
2. **Old gear lasts.** Top gear stays useful about two thirds of the way through the next 30 levels.
3. **Specializations trend together** from greens to top gear. Each class jumps as abilities and talents come online, and those jumps don't have to line up.
4. **Gear matters.** At the cap a bare character is far weaker than a geared one.
5. **Dungeons are enough.** Players who only run dungeons reach top power; raiders sit slightly ahead, and set bonuses mostly change how a specialization plays.
6. **Crafting keeps up.** The best crafted gear matches the tier its materials come from.
7. **Group size doesn't change gear quality.** Small and large raids drop the same gear; larger groups get more drops per person.
8. **Secondary stats are a choice.** Taking one is noticeable, focusing one changes how you play, and top gear reaches diminishing returns.
9. **Everyone grows together.** Tanks gain survival per tier as others gain damage, and heals grow at the same rate against tank health.
10. **Solo fights trend the same at every level:** the base line's kill time, health per kill and time to live, with class jumps around them.
11. **No resets.** No stat squishes, item level resets or ability rewrites. More levels come 30 at a time, with a new world built from the old one that characters travel to. Nothing is replaced, so there's no catch-up gear.
12. **Item level reads like profession skill,** about 5 a character level.

### Stat weights

Rule 8 measured: what a point of each stat is worth to a specialization (`wanderdelve-botsim --weights`, and the `weights` kind of `wanderdelve-balance`), on uncommon gear in the solo fight and in the other fight shapes the sims have.

- **No sure pick:** in each specialization, the best secondary is worth at most **1.5 times** the worst.
- **Specializations differ:** a class's specializations don't all have the same best secondary.
- **Haste shows both ways:** where haste speeds a resource as well as actions (energy regen is hasted, mana regen isn't), the weights show it, and tuning evens it out against them.

### Tank spikes

How spiky a tank's damage taken is, not just how much (every sim report, and the `tank` kind of `wanderdelve-balance`): the damage in each 5 s window of a fight, as a share of its most health, against same-level elites, as the healers' pace rule assumes.

- **Tanks are alike:** at a level and gear tier, the tanks' worst 5 s are within about **15%** of each other.
- **No tank is spiky:** a tank's worst 5 s is at most **1.5 times** its average 5 s. A dodging tank is the one most likely to miss.

### Structure

- **Item level means power.** The gear a character quests in is 5 item levels a character level (`wanderdelve_rules::items::item_level_for`). Quality is a band of item levels, not a multiplier: better gear has a higher item level. Epics can carry a third secondary stat; anything else carries two.
- **One budget curve** sizes stats, weapon damage (two-handers 1.3 times) and armor: fast early, then a steady share more each item level. A caster's weapon gives spell power in place of weapon damage, sized the same. Any weapon held by a class whose first primary stat is intellect is a caster's weapon, and a wand is one for anyone.
- **Rating cost** follows the budget of the gear for your level, so a share of an item's budget is worth the same at every level. Below 20 a character wears fewer uncommons, so it has less from ratings.
- **Armor's cut** grows with typical armor for the attacker's level, so each armor type cuts the same share at every level.
- **Small base stats**, so gear carries most of a character's power at the cap.
- **Bases:** each damage, heal or absorb that scales by a stat has a flat base too, nine times its stat share times that stat at level 1 in whites, so a fresh character's hits are about 90% base. The level curves grow the base with the rest, and gear's stats grow faster, so gear's share of a hit rises from about 5% at 1 to about 60% at 60.
- **Level curves** on ability amounts and auto-attack: the game's default, then a class's, a specialization's and an ability's (or a class's auto-attack curve), multiplied together. Each is `[level, multiplier]` points with straight lines between and flat outside. The default is fitted so a character with no specialization in worn gear follows the base line, so early on it carries what gear will. A class and a specialization can each give heals, periodic heals and absorbs a `healCurve` in place of their `levelCurve`, so a healer's heals and its damage can be tuned apart.
- **Mob numbers are worked out** from the base line and a character in worn gear, so they keep working past 60, and early on they're sized against whites.
- **The ladder at each cap:** D0, dungeon blues with sets, a full tier step over the cap's greens; D1, heroic dungeons; R1, raids, at D1's power with sets; D2, harder heroics; R2 at D2's with sets; D3 and R3 the same again. Every tier exists from the start.
- **Sets:** one bonus idea per specialization, the same at every tier, sized by the item level of the pieces worn, so an upgrade never costs a bonus, and pieces from different tiers count together.
- **Harder content gets its own target curves** (elite, each dungeon and raid tier), measured against a group geared from the tier before, not damage multipliers on normal mobs.

### Numbers, as they stand

- 5 item levels a character level; a level 60 character's greens are item level 300.
- The budget grows about 0.69% an item level, 3.5% a character level.
- A tier step is 25 item levels, about a fifth more budget; R3 sits 100 over the cap's greens, and greens of 20 levels later catch it.
- Gear is about 85% of a character's power at 60, a fighter's and a caster's alike.
- Typical gear gives about 10% crit and 10% haste, and focusing a third of each item's budget on one about 20%. Worn gear gives about 5% at 10, rising to that by 20.
- Typical leather cuts about 15% of a same-level attacker's physical damage, cloth 8%, chain 18% and plate 21%, at every level: plate wearers take about 0.93 of what leather wearers do, and chain 0.96. Heavier armor is only a little tougher, and no armor type is exempt from the health per kill target; tanks reach theirs with their own kit.
- Set bonuses add about 5% net.
- The default level curve is 1.36 at level 1, 1.55 at 2, 1.65 at 5, 1.78 from 10 to 20, 2.2 at 30, 2.6 at 45 and 2.45 from 60.
- Fighting bare-handed does half what a common one-handed weapon of your level does, so any weapon does more.
- Past 60 the base line grows its damage a second 3% a level (a first guess).
