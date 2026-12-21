# Curve pass (user decisions 2026-12-18, recorded in plans/classes-simple-four.md)

Lean and reduced are no longer guessed rotations. For each spec at 10, 20, 30, 40, 50, 60:

1. Greedy build: start from the single ability that alone gets closest to full play's output, then add
   abilities one at a time, each step the one that raises output most per unit of complexity, until the
   full kit is in. Complexity: 1 for a core button; 2 for a situational button or a cooldown of 1 min or
   more (rarely remembered), so long cooldowns tend to come after the core spells. A subset rotation is
   full play's priority list filtered to the included abilities (keep its conditions). Healers: the heal
   model with the same filtering; output is mana efficiency, counted only once nobody falls (a subset
   that loses people isn't viable yet). Tanks: threat.
2. Target curve, share of full play: the 1st ability about 40%; 2/3 at about 2 abilities at 10, 3 at 20,
   4 at 40, 5 at 60; 90% at about 4 at 10 and 7-9 at 60 (interpolate between); 100% with the full kit.
   Pass: the measured curve stays within about 5 points of the target everywhere.
3. Where it doesn't fit, retune the kit's numbers (yours to set) so it does, keeping full play on target
   in the winning gear and talents (new stat prices: ./pr2), and re-check that no loophole beats full.
   Never remove abilities from a rotation just to weaken it: lean emulates a weaker or distracted player.
   Watch for a filler so strong one button reaches 2/3.
4. The old "Very lean play" and three-rotation tables become: the greedy order per level, the abilities
   at the lean and reduced points, and the measured curve as a few numbers. Keep it short; no big tables.
   Mark anything that changes ability wording as pitch.
5. Report in under 150 words: per spec, does it fit, what changed, open questions for the user.
