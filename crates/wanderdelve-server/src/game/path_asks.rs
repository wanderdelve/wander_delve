//! A player can ask for the way somewhere (findPath in the protocol), so bots walk the ways mobs do
//! and the play page can walk you where you point. The server only answers: the client walks the way
//! with moves, which the server checks as it does any others. A search is the costliest thing a tick
//! does, so a player only gets one so often, and players only so many each tick. Ported from the Go
//! server's pathAsks.go.

use wanderdelve_nav::{
    NavGround, PATH_FAR_FT, RADIUS_SHARE, STRIDE_SHARE, StrideGround, find_path, horizontal,
};
use wanderdelve_protocol::messages::{PathFromServer, RefusedFromServer, ServerMessage};

use super::Game;

/// How often a player can ask for a way, seconds, once it's asked for its burst.
pub const PATH_ASK_EVERY: f64 = 1.0;
/// How many ways a player can ask for at once.
pub const PATH_ASK_BURST: f64 = 3.0;
/// How many ways players can ask for in a tick.
pub const PLAYER_SEARCHES_PER_TICK: usize = 2;
/// How far a player reaches, feet, which its stride and width on the ground are shares of, as the Go
/// server's combat.PlayerReach.
pub const PLAYER_REACH: f64 = 4.5;

/// How many ways a player could ask for as of when it last asked.
#[derive(Debug, Default, Clone, Copy)]
pub struct PathAsks {
    spare: f64,
    /// When it last asked, by the game's clock; None till it first does.
    at: Option<f64>,
}

impl PathAsks {
    /// Spends one of a player's asks, if it has one to spend now.
    pub fn take(&mut self, now: f64) -> bool {
        self.spare = match self.at {
            None => PATH_ASK_BURST,
            Some(at) => PATH_ASK_BURST.min(self.spare + (now - at) / PATH_ASK_EVERY),
        };
        self.at = Some(now);
        if self.spare < 1.0 {
            return false;
        }
        self.spare -= 1.0;
        true
    }
}

/// The answer to a player asking for the way to `to`: the places to walk through, or none and why.
fn answer(to: [f64; 3], places: Vec<[f64; 3]>, why: &str) -> ServerMessage {
    ServerMessage::Path(PathFromServer {
        spot: to,
        places,
        why: why.into(),
    })
}

impl Game {
    /// Answers a player asking for the way to `to`, from where the server has it now, ending within
    /// `short` of it.
    pub(super) fn find_path_for(&mut self, id: i64, to: [f64; 3], short: f64) {
        if !to.iter().chain([&short]).all(|v| v.is_finite()) || short < 0.0 {
            let why = "that's not a place".into();
            let refused = RefusedFromServer {
                ability: String::new(),
                why,
            };
            self.send(id, &ServerMessage::Refused(refused));
            return;
        }
        let now = self.seconds();
        let (from, continent, may) = {
            let Some(mut p) = self.combat.state.player_mut(id) else {
                return;
            };
            let may = horizontal(p.at, to) > PATH_FAR_FT
                || self.player_searches < PLAYER_SEARCHES_PER_TICK && p.path_asks.take(now);
            (p.at, p.continent.clone(), may)
        };
        let m = if horizontal(from, to) > PATH_FAR_FT {
            answer(to, vec![], "that's too far to find a way to")
        } else if !may {
            answer(to, vec![], "you've asked for ways too often: wait a moment")
        } else {
            self.player_searches += 1;
            // A sim's arena stands in for every continent's ground.
            let arena = self.combat.state.arena.clone();
            let ground: Option<&dyn NavGround> = match &arena {
                Some(a) => Some(a.as_ref()),
                None => self
                    .grounds()
                    .get(&continent)
                    .map(|g| g.as_ref() as &dyn NavGround),
            };
            let way = match ground {
                // Where the ground isn't known, the way is straight there.
                None => Some(vec![to]),
                Some(g) => {
                    let walker = StrideGround {
                        ground: g,
                        stride: PLAYER_REACH * STRIDE_SHARE,
                        radius: PLAYER_REACH * RADIUS_SHARE,
                        mob: false,
                    };
                    find_path(&walker, from, to, short, PATH_FAR_FT)
                }
            };
            match way {
                Some(way) => answer(to, way, ""),
                None => answer(to, vec![], "there's no way there"),
            }
        };
        self.send(id, &m);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conn, character, enter, fixture_world};
    use super::super::*;
    use std::path::Path;

    /// The fixture's world with a hall standing on its ground at (440, 440): 40 ft east by 20 south,
    /// split down the middle at x 460 by a wall, a door out of each half, west and east; and the
    /// folder it's in, kept as long as it's played.
    fn hall_world() -> (Arc<World>, tempfile::TempDir) {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for e in std::fs::read_dir(from).unwrap() {
                let e = e.unwrap();
                if e.file_type().unwrap().is_dir() {
                    copy(&e.path(), &to.join(e.file_name()));
                } else {
                    std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
                }
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/world");
        copy(Path::new(fixture), dir.path());
        let placed = dir.path().join("places/continents/main/placed/0_0.json");
        let mut p: serde_json::Value = serde_json::from_slice(&std::fs::read(&placed).unwrap()).unwrap();
        p["structures"] = serde_json::json!([{"id": "strc0001", "structure": "stru0001",
            "at": [440, 18.25, 440], "turn": 0, "tiles": [[0, 0]]}]);
        std::fs::write(&placed, serde_json::to_vec(&p).unwrap()).unwrap();
        std::fs::create_dir_all(dir.path().join("structures")).unwrap();
        std::fs::write(
            dir.path().join("structures/stru0001.json"),
            r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
                "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
                "walls": [
                    {"from": [0, 0], "to": [40, 0]},
                    {"from": [40, 20], "to": [0, 20]},
                    {"from": [0, 20], "to": [0, 0], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
                    {"from": [40, 0], "to": [40, 20], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
                    {"from": [20, 0], "to": [20, 20]}]}]}"#,
        )
        .unwrap();
        (Arc::new(World::open(dir.path()).unwrap()), dir)
    }

    /// A game of the world with Ada in it, standing on the ground at (x, z); her session and connection.
    fn ada_at(world: Arc<World>, x: f64, z: f64) -> (Game, u64, Conn) {
        let at = Ground::new(world.files.clone(), "main").standing(x, z).unwrap();
        let mut game = Game::new(world, None);
        let position = Some(Position {
            continent: "main".into(),
            at,
            yaw: 0.0,
        });
        let (session, mut conn) = enter(
            &mut game,
            Character {
                position,
                ..character(1, "Ada")
            },
        );
        conn.heard();
        (game, session.unwrap(), conn)
    }

    /// Ada asks for a way, and the places and why she's told.
    fn ask(game: &mut Game, session: u64, conn: &mut Conn, json: &str) -> (Vec<[f64; 3]>, String) {
        game.handle(Event::Message {
            id: 1,
            session,
            message: serde_json::from_str(json).unwrap(),
        });
        // The mobs near may notice her meanwhile.
        let mut heard = conn.heard();
        heard.retain(|m| m["type"] == "path");
        assert!(heard.len() == 1, "{json}: heard {heard:?}");
        let places = serde_json::from_value(heard[0]["places"].clone()).unwrap();
        let why = heard[0]["why"].as_str().unwrap_or_default().to_string();
        (places, why)
    }

    #[test]
    fn a_player_is_told_the_way_round_a_wall() {
        let (world, _dir) = hall_world();
        let (mut game, session, mut conn) = ada_at(world, 500.0, 452.0);
        let (way, why) = ask(
            &mut game,
            session,
            &mut conn,
            r#"{"type":"findPath","spot":[450,18.25,450]}"#,
        );
        let to = [450.0, 18.25, 450.0];
        assert!(
            why.is_empty() && way.len() >= 2 && way.last() == Some(&to),
            "way {way:?}, why {why:?}"
        );
        assert!(
            way.iter().any(|p| p[0] < 440.0),
            "the way {way:?} doesn't go round to the west door"
        );
    }

    #[test]
    fn on_ground_it_doesnt_know_the_way_is_straight_there() {
        let mut game = Game::new(fixture_world(), None).without_ground();
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        conn.heard();
        let spot = r#"{"type":"findPath","spot":[260,0,60]}"#;
        let (way, why) = ask(&mut game, session.unwrap(), &mut conn, spot);
        assert!(
            why.is_empty() && way == vec![[260.0, 0.0, 60.0]],
            "way {way:?}, why {why:?}"
        );
    }

    #[test]
    fn a_player_is_told_why_there_is_no_way() {
        let (world, _dir) = hall_world();
        let (mut game, session, mut conn) = ada_at(world, 500.0, 452.0);
        let (way, why) = ask(
            &mut game,
            session,
            &mut conn,
            r#"{"type":"findPath","spot":[460,18.25,450]}"#,
        );
        assert!(
            way.is_empty() && why == "there's no way there",
            "into the wall: way {way:?}, why {why:?}"
        );
        let (way, why) = ask(
            &mut game,
            session,
            &mut conn,
            r#"{"type":"findPath","spot":[720,50,452]}"#,
        );
        let far = "that's too far to find a way to";
        assert!(way.is_empty() && why == far, "far: way {way:?}, why {why:?}");
        game.handle(Event::Message {
            id: 1,
            session,
            message: serde_json::from_str(r#"{"type":"findPath","spot":[490,50,452],"short":-1}"#).unwrap(),
        });
        let heard = conn.heard();
        assert!(
            heard.len() == 1 && heard[0]["type"] == "refused" && heard[0]["why"] == "that's not a place",
            "a bad place: heard {heard:?}"
        );
    }

    #[test]
    fn players_ask_for_ways_only_so_often() {
        let secs = Arc::new(std::sync::Mutex::new(1_800_000_000.0));
        let c = secs.clone();
        let clock: Clock = Arc::new(move || UNIX_EPOCH + Duration::from_secs_f64(*c.lock().unwrap()));
        let mut game = Game::new(fixture_world(), None)
            .without_ground()
            .with_clock(clock);
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        let session = session.unwrap();
        conn.heard();
        let often = "you've asked for ways too often: wait a moment";
        let asks = |game: &mut Game, conn: &mut Conn| {
            ask(game, session, conn, r#"{"type":"findPath","spot":[260,0,60]}"#).1
        };
        let pass = |game: &mut Game, by: f64| {
            *secs.lock().unwrap() += by;
            game.tick();
        };
        let (a, b, d) = (
            asks(&mut game, &mut conn),
            asks(&mut game, &mut conn),
            asks(&mut game, &mut conn),
        );
        assert!(
            a.is_empty() && b.is_empty() && d == often,
            "in one tick: {a:?}, {b:?}, {d:?}"
        );
        pass(&mut game, 0.05);
        let (a, b) = (asks(&mut game, &mut conn), asks(&mut game, &mut conn));
        assert!(a.is_empty() && b == often, "past its burst: {a:?}, {b:?}");
        pass(&mut game, 1.0);
        let a = asks(&mut game, &mut conn);
        assert!(a.is_empty(), "a second on: {a:?}");
    }
}
