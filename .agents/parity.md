# Parity with the Go game server

What of the Go server (`nevinera/delve`, `game-server/internal/game`) this one doesn't do yet. Everything not listed here is ported.

## Not ported

Nothing.

## Left out on purpose

- **Layering** (layering.go): Go opened another copy of the world once a layer had 500 players. A server here runs its world once, for the players on it, so there's nothing to layer.
- **Guilds** (guilds.go and the guild chat): WanderDelve has none, so there's no `/guild`, guild chat or `guildChat`.
- **The sim's Observer page and real-time runs** (`internal/sim` observe.go): the native client will show a running game.

## Added

Messages the native client uses that the Go server doesn't have:

- `bossFight`, a boss with a boss track starting its fight, going into a later phase, and winning or wiping, for its music.
- `gridSpots`, to read and set the statuses in the spots round each party grid cell. The old client kept them through Rails.
- `linkstone`, where the Linkstone you used goes, and `travel`, to go there.
- `portals`, the portals into dungeons that won't have you now, and why.
- `questMarks`' `continent` and `at`, where each NPC with something for you stands, so the maps mark those out of sight.
- `flags`, the character flags you have.
- `shownItem`'s `iconColors`, the colours an item's icon is drawn in.
- `shownItem`'s `following`, `followsAs` and `otherPrimaries`: how much of an item's stats follows the wearer's specialization, as which stat now, and the stats it would be for the class's other specializations.
- `pushedBack`, a hit pushing back someone's cast or cutting their channel short. Go had no pushback.
- `ladders`, where the ladders on your continent are. Go had no ladders.
- `using`, and a character's `using`, someone near you busy using an object, gathering or making something, so they're shown at it. Go told only the user.
- `move`'s `pace`, the share of the usual speed a slowed or hastened player or mob goes at, so others see it move and step at that speed. Go told no one else.
- `copies` and `resetCopy`, your copies of dungeons with their timers, and resetting one for a fresh one next time. Go's copies weren't listed or reset on purpose.
- `mark` and `marks`, putting marks over targets that a party sees: 1 to 9, the leader's attack order and symbols. Go had no marks.
- `tavern`, a Tavern's roster of hirelings, and the `hirelings` talk choice that asks for it. Go had no hirelings.
- `hire` and `dismiss`, a party leader hiring a Tavern's hirelings and dismissing them, and the `hireling` mark and `holds` symbol on a party member. Go had no hirelings.
- `hireling`, a party leader ordering a hireling from its bar, and a party member's `order`, `attacking` and `reviveCost`. Go had no hirelings.
- A character's `form`, the look a `transform` status gives it, such as Newt's newt, drawn over its own `look` till it ends. Go put the form in `look` as someone came into view, so the old client couldn't turn them back.
- `POST /reports`, an HTTP route for filing problem reports with a screenshot, which the save file keeps. The old client filed them through Rails.

## Ported differently

- A person with a two-handed weapon attacks with a strike key-posed by hand, stock-models' `TwoHand_Strike`. The old client played a chop made in code.
- Each kind of melee swing an ability names, such as `stab`, `kick`, `spinningAttack`, `groundSlam` or `shieldBash`, plays its own clip where a person has one that fits what they hold. The old client played every kind as a plain attack or heavy attack.
- People are drawn on bodies of their own, not the old client's: about four heads tall, with a body type (male, andro or female) in place of the Bust slider and six hair styles. Their armor is built on the same tubes in its own colors, each type as the old armor reads (a cloth robe and hat, leather with a brimmed hat, chain marked as mail with a coif, plate with an open-faced helm), worn fine, tattered (faded, patched, holed, its hems torn) or savage (dented, grimy, with bone spikes at the shoulders, hands and head). Without shoulder armor there are no pads. They have beards, mouths by expression and lips, earrings, a necklace and a crown, and glasses, sideburns, a scar, an eyepatch or war paint. Creatures on a person's skeleton are built on the same bodies in their bodies' colorations, with the head, eyes and body type their bodies' looks say, and their ears, noses and tusks, their muzzles and horns, and tails and wings on bones of their own; their lower bodies, extra arms, flesh and monster hair aren't drawn yet. Nothing uses the packages' `humanoid` model.
- A patroller keeps to the floor it's placed on, in a cave, on a bridge or in a building. Go put every patroller on the ground.
- Every character has Stealth, beside Homeward, and using it again ends it. In Go only a class or origin gave stealth.
- A tree or object placed in a tile stands on the lowest ground round its footprint that's there. Go counted ground past the world's edge as 0, which sank one on the edge to 0.
- A run of quests that name each other as `next` gets no stock achievement. Go made one for every run. An author writes one for a storyline that deserves it.
- The achievements version is a hash of the achievements as this server reads them, not Go's. Characters brought over catch up once, on first entering.
- Readables, secrets and achievements are kept in memory and saved as rows, as are a character's kept statuses.
- Ground near players is made ahead of them on a thread of its own, and mobs wait for it rather than holding up the game. Go made it when it was first asked for, which held up the game for seconds.
- An NPC placed with no `wander` stands where it's placed. Go had it stray 30 ft, as a mob does, so quest givers walked off from those talking to them.
- Restart warnings start on SIGTERM, as in Go, and the server stops a minute later or at a second signal. They also warn before `game stop` stops a Game while its server keeps listening.
- The combat log and meter are turned on by `COMBAT_LOG_DIR` and `COMBAT_METER`, as in Go, or by `--combat-log-dir` and `--combat-meter`.
- Players are kept in the save file, made from Rails' accounts by handle. A player's characters go by the player's name in play, and a player plays one at a time. They share the player's persona, so chat, ignores, allies and friends find the player by name, and one mailbox. The browser client still logs in by a character's own name.
- Gathering nodes a status reveals, as Stonesense does, are marked on the map and the minimap. The old client stood a column of light over each. `revealed` is true for all of them within the status's reach, where Go had it only for those past what you'd be told of anyway.
