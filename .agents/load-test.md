# Load test

The target is 20 players on 1 vCPU. The server meets it: 20 bots settle at about a third of one core.

## Running it

```sh
cargo build --release -p wanderdelve-server
target/release/wanderdelve-server load-test --world <World package> --bots 20 --secs 90 --port <port>
```

It makes a save file with a character for each bot, at `--level` (10 by default) and in the world's first class. It serves the world from that file in a child process on `--port`, which defaults to `DELVE_GAME_PORT`. Each bot is one of `wanderdelve-bots`' runners: it enters, wanders within 150 ft of the spawn, fights mobs within 120 ft with its class's abilities, and talks every 30 s. It finds its way by asking the server (`findPath`), as players' walk-to does. Once a second it reads the server's CPU time and memory from `ps`. `--server-log <file>` keeps the server's log, at the level `RUST_LOG` asks for.

"Settled" is the run's second half, after the ground near everyone has been made. Per player divides that by the bots still playing. The server log shows bots dropped in the last second: they've stopped reading as the run ends, and don't count.

### Lag and mashing

- `--lag-ms <ms>` holds each message back that long each way between the bots and the server, as a server far off does.
- `--spam <ability>` has the bots fight with only that ability, pressing it `--spam-rate` times a second (8 by default) from a second before they think they're free, as a player mashing it does.
- `--casts <file>` writes a line for each press a bot makes and each `used`, `queued`, `refused`, `stopped` and `hit` it hears of its own casts, with the seconds since the bots began.

Mage bots mashing Bolt (2.5 s cast) start a bolt every 2.5 s with no lag, with 150 ms and with 400 ms, measured 2026-12-22.

## Results

Measured on 2026-12-09, on an Apple M6 with 12 cores, against the testbed world at b7e53fe, for 90 s:

| bots | settled CPU, % of a core | per player | memory | sent to each player |
|---|---|---|---|---|
| 1 | 7 | 7% | 370 MB | 8 KB/s |
| 20 (19.6 playing) | 33 | 1.7% | 395 MB | 12 KB/s |
| 40 (39.1 playing) | 32 | 0.8% | 420 MB | 18 KB/s |

An idle server with no one on uses no CPU and about 60 MB.

A cloud vCPU is slower than one of these cores, so expect around twice the CPU there. That's still under one core for 20.

## Hot spots

- **Ground near new arrivals.** Making the ground near a place takes a few seconds the first time: the meshes of its objects, and what mobs can climb onto. Go did that on the game's thread and held the game up; here it's made on a thread of its own, ahead of where players are, and mobs near new arrivals stand still till it's ready. Finding what mobs can climb onto was also quadratic in a plate's faces, and isn't now.
- **The world's own cost.** The first player wakes the mobs near them, which costs about 15% of a core. Each player after that costs 1% to 2%. Mobs looked for players by going over every unit each tick, and now keep the players apart.
- **Memory** is mostly the ground caches: 60 MB idle, about 300 MB once the ground near the spawn is made.
- **Bytes sent** grow with how many are near each other, since everyone here crowds one spawn: 12 KB/s each for 20, which comes to under 2 Mbit/s in all.

A faster hash for the ground caches' keys was tried, and made no measurable difference.
