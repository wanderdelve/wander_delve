# Fill it

Steps 14 to 17 of [building a zone](SKILL.md).

## 14. Camps

For each camp, build with [make-scene](../make-scene/SKILL.md) what its holders made and what they've left lying round. Then add mobs beyond the quests' own, round its objects:

```sh
delvedit spawn-area add $W --name "Gull camp" --points '[[900,900],[1100,900],[1100,1100],[900,1100]]' \
  --spawns '[{"creature": "stock-gameplay:bandit-raider", "density": 25, "levels": [6, 7]}]' --packages $P
```

`density` is mobs per 512 ft square, so a small outline needs a big one. A camp has 4 or 5 mobs. The command prints those it placed. `spawn-area scatter --seed N` deals them again.

## 15. A rare, landmarks and secrets

**A rare.** At least one: a creature with `rare: true` that fits the zone's themes, wandering a stretch no quest sends players to. [make-creature](../make-creature/SKILL.md) makes one if none fits.

**Landmarks.** 3 to 5, each tied to a theme or force, such as a spire where the corruption began or a lone tower on a ridge. Each is seen from a road or hub, so render it from there.

**Secrets.** Small scenes for players who wander, each telling a bit of lore no quest does.

- Find the sizable places no quest gives a reason to visit. Most deserve one or two.
- Put each where a player who only does the quests won't come across it, and getting there takes effort: up a tangled hill by its one way, or behind a waterfall. No command measures that, so judge it from the map.
- Its props show what happened there: a last camp, a hidden shrine, a fight nobody won.
- Give it a hint seen from a road or hub, such as a light or a trail of belongings, and render the view from there.
- At its heart is the one thing a player finds. `delvedit finds change $W --id OBJECT --secret counted --fields JSON` makes an object a secret, with fixed items in its `loot`, `text` to read, or both. Use `uncounted` only for one behind something else, or far harder to find than the rest.
- Nothing needs one to go on.

`finds list --zone ZONE` counts them, and says which break the rules.

## 16. Wildlife

Large spawn areas with a low density, over the open ground between camps.

- Creatures that fit each biome, at the levels of the hubs nearby. Give a creature its zone's levels when those it suggests don't fit: any creature can be any level. A couple of levels over or under the zone's is fine. `review` and `unit check` warn about the ones that reach further.
- Sparse enough to cross mostly without a fight, and mostly off the roads, so the roads stay the easier way.
- [Zone sizes](../../../docs/zones.md) has the mobs per 512 ft square and the total.

Now `fill` the zone's trees and rocks too, then `clear-scatter` round the buildings, roads and camps.

## 17. Gathering and trainers

1. `delvedit gather fill $W --profession ID --zone ZONE --packages $P` for each that `gather professions` lists. It says which skill bands nothing here suits.
2. Where one's short, add the kind of place it names, such as old trees or a graveyard, and fill again.
3. Give each profession a trainer, at a hub that fits it.
4. `review --professions` shows each one's skill in green, yellow and red runs, from 5 times the zone's lowest level to 5 times its highest. Work through the red: more points, a creature to skin, a vendor for a reagent.
5. `profession sources` says which recipes' ingredients are hard to find.
