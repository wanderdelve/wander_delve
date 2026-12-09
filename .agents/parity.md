# Parity with the Go game server

What of the Go server (`nevinera/delve`, `game-server/internal/game`) this one doesn't do yet. Everything not listed here is ported.

## Not ported

- **Look clamp** (gear.go `withinBase`, worlds/bodybase.go): a humanoid look isn't brought inside its origin's body base on entering. It needs the person base data ported with it.
- **Class picking** (game.go `ClassesToPick`, the `pick` message): a character without a class isn't offered one. The Go server served this to the Rails new-character page.
- **Admin `/give` with rolls** (bags.go `giveRolled`, `starterIDs`): `/give` hands over the item, unrolled.
- **Heal sizes for the balance report** (simheals.go): the sim covers damage only.
- **Headless whole-game sim** (simhub.go, simrails.go): only needed for `internal/sim`-style scenarios.
- **Layering** (layering.go): this server runs one layer. It isn't planned.

## Ported differently

- The achievements version is a hash of the achievements as this server reads them, not Go's. Characters brought over catch up once, on first entering.
- Readables, secrets and achievements are kept in memory and saved as rows, as are a character's kept statuses.
- Restart warnings start on SIGTERM, as in Go, and the server stops a minute later or at a second signal.
- The combat log and meter are turned on by `COMBAT_LOG_DIR` and `COMBAT_METER`, as in Go, or by `--combat-log-dir` and `--combat-meter`.
