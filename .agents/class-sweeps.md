# Class sweeps

`wanderdelve-sweep` compares ways to play each damage specialization. It sims every rotation in every gear focus, at each level and gear tier, and writes a page for each class, `<class>-sims.md`. The pages don't prescribe a rotation. They show which ones come out ahead, by how much, and which are too close to call.

## Running it

```sh
cargo run --release -p wanderdelve-sim --bin wanderdelve-sweep -- --world WORLD      # every damage specialization
cargo run --release -p wanderdelve-sim --bin wanderdelve-sweep -- --world WORLD --only druid,paladin/avenger --levels 20,60 --gear uncommon
```

A World offers the classes its settings list. To sweep a System on its own, give its folder and where its rotations are: `--world stock/stock-gameplay --rotations-dir data/stock-gameplay`.

Use a release build. `--help` lists the options: the grid (`--levels`, `--gear`, `--packs`, `--runs`, `--seconds`), how many sims run at once (`--jobs`), and where the pages go (`--out`, `tmp/sweep` by default). Rotations come from `rotations/<class>.json` under `--rotations-dir`, this repo's `data/` by default. Progress goes to stderr, a line as each rotation starts.

Each cell's result is kept in `--cache`, keyed on everything that goes into it: the class, the rotation, the focus, where it's fought, the runs and length, and the sweep program itself. After a change to one class or rotation, a rerun sims only its cells. After a change to the combat code, a rerun sims everything. A stopped sweep picks up where it was.

## What it sims

- **Jobs:** a rotation says what it's `for`. The sweep ranks `damage`, `cleave` and `aoe` rotations, for specializations whose role is `damage`.
- **Gear focuses:** the rotations file's `focuses`, each leaning typical gear's secondary ratings toward some stats.
- **Gear tiers:** `worn`, the gear a character of the level really wears, or a whole set of a quality and item levels over typical, as `uncommon+10`. Worn gear leans only its uncommons, so focus matters less there.
- **The fight:** one character against a normal mob of its level that never dies or fights back.
- **Packs:** the same fight against 2, 3 and 5 of the mob, with damage on any of them counted, in the first gear tier only. The rotation's target is always the first mob, so damage over time lands on one.

## Reading a page

- **A cell** is `rank · damage a second`, with the rotation in its best focus at that level and tier.
- **Rank** is one more than how many rotations are clearly ahead: their means are over 2 standard errors of the difference apart.
- **`=`** marks a shared rank. Ties don't chain: A can tie B and B tie C while A is clearly ahead of C.
- **Identical rows** mean the rotations played the same fight. Usually one leaves out something the fight never calls for.
- **Best focus** says "any" when no focus is clearly ahead, and "crit or haste" when those two tie at the top.
- **Area checks** are the class design's rules. Cleave beats single-target on 3 by under 10%, and usually on 2. AoE loses to single-target on 3 and beats it on 5. Each says `ok`, `fails` or `warns`, with how much more the job's best rotation does.
