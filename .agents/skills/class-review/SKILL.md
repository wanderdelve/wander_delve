---
name: class-review
description: Review the classes as players who optimize at the level cap would. Find solved choices, dominant stats, exploits and what the sims miss, check each against the code and data, and settle them with the user one at a time. Use after a pass of class design or tuning, or when asked how players would pick the classes apart.
---

# Review the classes as an optimizer would

Some players read the data files, write simulators and publish best builds. Any choice they can solve on paper isn't a choice. Find those spots first. Review every class together, since most findings cross classes.

## 1. Read everything

- The class records in `stock/stock-gameplay`, and any design notes the user points to.
- [Class design](../../../docs/class-design.md) and [balance](../../../docs/balance.md). Breaking a written rule is a bug. Something no rule covers is a broader question.
- The latest [sweep pages](../../class-sweeps.md), and what earlier reviews decided. Don't raise a settled matter again unless the classes have broken it since.

## 2. Look through their eyes

Only what matters at the cap. For each specialization:

- **Solved choices.** Does one rotation or resource policy win by plain arithmetic? Work it out per point of resource and per second.
- **Dominance.** Is one option better than another in every way? Is a signature ability beaten by a shared one?
- **Stats.** What does each secondary stat do, as the rules apply it? Does one count twice, or stop mattering in a long fight?
- **Talents.** Can a tier be solved? Plain percents can.
- **What the sims leave out.** Fight length, packs, long cooldowns, downtime.
- **The group.** What does each class bring, which is a must, and which brings nothing?
- **Exploits.** Loops that farm, such as resets on a kill, reflects and refunds. Effects that count something twice.
- **Control and threat.** How many mobs can one player lock down? Does threat matter to anyone?

List the findings by kind, then split the broad ones from those of one class.

## 3. Check every claim

A wrong premise wastes the user's attention. Before you say how something works, find it:

- the stat sheet, level curves and diminishing returns in `crates/wanderdelve-rules`
- threat, control and statuses in `crates/wanderdelve-combat`
- what a class really has, with `delvedit class show` and `jq`
- what players can see, in the client's tooltips

Work the sum on the class's own numbers, and show it in a line.

## 4. See how others solved it

Look up how established online games and the people who study them handle it. Say what you found, and whether you looked it up or remember it. Never name other games in anything committed or on GitHub. Describe the rule.

## 5. Settle them one at a time

Give a short overview, then take each finding in turn, broad ones first: the problem with its numbers, how others do it, what you'd do, and one question. Reread the open findings when the user sets a principle, since some will shrink or go.

Write down each decision with its reason, in a dated note outside the package.

## 6. Sort the outcomes

- A design rule goes in [class design](../../../docs/class-design.md).
- A measured target goes in [balance](../../../docs/balance.md).
- Code work is an issue. Check for one that covers it first.
- A change to one class goes to [make-class](../make-class/SKILL.md), after the broad decisions.

Check how a thing works before calling it a problem, and ask what players at the cap care about before counting something against a class.
