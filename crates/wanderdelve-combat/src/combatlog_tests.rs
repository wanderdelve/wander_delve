//! combatlog_test.go's tests of the combat log, over fightingWorld's goblins.

use std::io::Write;
use std::sync::{Arc, Mutex};

use wanderdelve_protocol::messages::HitFromServer;

use crate::combatlog::{CombatLog, DailyFiles, LogLayer, LogLine, message_type};
use crate::harness::Fight;

/// A writer the test can read back.
#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buffer {
    fn lines(&self) -> Vec<LogLine> {
        let b = std::mem::take(&mut *self.0.lock().unwrap());
        String::from_utf8(b)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
            .collect()
    }
}

/// Hands the log what combat told of units, and ticks it, as a layer does.
fn logging(f: &mut Fight, cl: &mut CombatLog) {
    let told = std::mem::take(&mut f.cm.state.told);
    let now = f.now();
    let l = LogLayer {
        number: 1,
        world: "them/vale@s".into(),
        cm: &f.cm,
    };
    for b in told {
        cl.saw(&l, &b, now);
    }
    cl.tick(&l, now);
}

/// pass, with the log told each tick.
fn pass_logging(f: &mut Fight, cl: &mut CombatLog, s: f64) {
    let mut left = s;
    while left > 0.0 {
        f.pass(0.05);
        logging(f, cl);
        left -= 0.05;
    }
}

fn strike(f: &mut Fight, cl: &mut CombatLog, from: i64, on: i64, n: f64) {
    let now = f.now();
    let mut h = HitFromServer {
        from,
        on,
        effect: "damage".into(),
        ability: "bolt".into(),
        amount: n,
        ..HitFromServer::default()
    };
    f.cm.harm(Some(from), on, n, &mut h, None, now);
    f.cm.show_hit(on, on, h);
    logging(f, cl);
}

#[test]
fn the_combat_log_records_a_fight_from_beginning_to_end() {
    let (mut f, p) = Fight::goblins(0.5);
    let b = Buffer::default();
    let mut cl = CombatLog::new(Some(Box::new(b.clone())));
    logging(&mut f, &mut cl);
    pass_logging(&mut f, &mut cl, 1.5); // it notices, chases and swings
    strike(&mut f, &mut cl, p, -2, 1e6);
    pass_logging(&mut f, &mut cl, 0.2);
    let lines = b.lines();
    let mut types = std::collections::BTreeMap::<String, usize>::new();
    for line in &lines {
        *types.entry(line.kind.clone()).or_default() += 1;
        assert_eq!(line.fight, 1, "{line:?}");
    }
    let (first, last) = (&lines[0], lines.last().unwrap());
    assert!(
        first.kind == "begin" && first.world == "them/vale@s" && last.kind == "end" && last.why == "killed",
        "first {first:?}, last {last:?}"
    );
    assert!(
        types["who"] == 2 && types["where"] >= 2 && types["event"] >= 3,
        "types = {types:?}"
    );
    let who: Vec<_> = lines.iter().filter_map(|l| l.unit.as_ref()).collect();
    let player = who.iter().find(|u| u.id == p).unwrap();
    let mob = who.iter().find(|u| u.id != p).unwrap();
    assert!(
        player.class == "frst0001" && player.level == 1 && player.most["mana"] > 0.0,
        "player {player:?}"
    );
    assert!(mob.creature == "gobl0001" && mob.level == 1, "mob {mob:?}");

    // A mob that gives up ends its fight as a reset.
    strike(&mut f, &mut cl, p, -3, 1.0);
    pass_logging(&mut f, &mut cl, 0.1);
    let now = f.now();
    f.cm.give_up(-3, now);
    pass_logging(&mut f, &mut cl, 0.1);
    let lines = b.lines();
    let last = lines.last().unwrap();
    assert!(
        last.kind == "end" && last.why == "reset" && last.fight == 2,
        "last = {last:?}"
    );
    assert_eq!(message_type(br#"{"type":"hit"}"#), "hit");
    assert_eq!(message_type(b"[]"), "");
    assert_eq!(message_type(br#"{"type":"x"#), "");
}

#[test]
fn daily_files_write_a_file_a_day() {
    let dir = std::env::temp_dir().join(format!("wanderdelve-combatlog-{}", std::process::id()));
    let mut w = DailyFiles::new(dir.join("logs"), "combat");
    w.write_all(b"one\n").unwrap();
    w.write_all(b"two\n").unwrap();
    let matches: Vec<_> = std::fs::read_dir(dir.join("logs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(matches.len(), 1, "files = {matches:?}");
    assert_eq!(std::fs::read_to_string(&matches[0]).unwrap(), "one\ntwo\n");
    let name = matches[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("combat-") && name.ends_with(".jsonl"), "{name}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Someone in one fight hitting a mob in another brings both into one fight, which ends when every
/// mob in either is dead, and the meter's told of it once.
#[test]
fn fights_that_meet_merge() {
    let (mut f, one) = Fight::goblins(0.5);
    let class = f.cm.get(one).unwrap().fighter.as_ref().unwrap().class.clone();
    let two = f.enter(2, class, 1);
    let (mean, calm) = (-2, -3);
    let b = Buffer::default();
    let mut cl = CombatLog::new(Some(Box::new(b.clone())));
    let ended = Arc::new(Mutex::new(Vec::new()));
    let e = ended.clone();
    cl.ended = Some(Box::new(move |_, enc| {
        e.lock().unwrap().push((enc.id, enc.units.clone()))
    }));
    logging(&mut f, &mut cl);
    strike(&mut f, &mut cl, one, calm, 1.0);
    strike(&mut f, &mut cl, two, mean, 1.0);
    strike(&mut f, &mut cl, one, mean, 1.0);
    pass_logging(&mut f, &mut cl, 1.5);
    strike(&mut f, &mut cl, one, calm, 1e6);
    strike(&mut f, &mut cl, two, mean, 1e6);
    pass_logging(&mut f, &mut cl, 3.0);
    let ended = ended.lock().unwrap().clone();
    assert!(
        ended.len() == 1 && ended[0].0 == 1 && ended[0].1.contains(&one) && ended[0].1.contains(&two),
        "ended = {ended:?}"
    );
    let mut ends = std::collections::BTreeMap::new();
    let mut last = std::collections::BTreeMap::new();
    for line in b.lines() {
        if line.kind == "end" {
            ends.insert(line.fight, line.why.clone());
        }
        last.insert(line.fight, line.t);
    }
    assert!(
        ends.len() == 2 && ends[&1] == "killed" && ends[&2] == "merged",
        "ends = {ends:?}"
    );
    let now = f.now().0 as f64 / 1e9;
    assert!(last[&1] <= now - 2.0, "fight 1 still logging at {}", last[&1]);
    assert!(cl.fights[&1].is_empty(), "still open: {:?}", cl.fights[&1]);
}
