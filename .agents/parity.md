# Parity with the Go game server

What of the Go server (`nevinera/delve`, `game-server/internal/game`) this one doesn't do yet. Everything not listed here is ported.

## Not ported

- **Headless whole-game sim** (simhub.go, simrails.go): only needed for `internal/sim`-style scenarios.
- **Layering** (layering.go): this server runs one layer. Go opens another copy of the world once a layer has 500 players.

## Ported differently

- The achievements version is a hash of the achievements as this server reads them, not Go's. Characters brought over catch up once, on first entering.
- Readables, secrets and achievements are kept in memory and saved as rows, as are a character's kept statuses.
- Ground near players is made ahead of them on a thread of its own, and mobs wait for it rather than holding up the game. Go made it when it was first asked for, which held up the game for seconds.
- Restart warnings start on SIGTERM, as in Go, and the server stops a minute later or at a second signal.
- The combat log and meter are turned on by `COMBAT_LOG_DIR` and `COMBAT_METER`, as in Go, or by `--combat-log-dir` and `--combat-meter`.
