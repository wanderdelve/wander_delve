//! probe DIR LEVEL PACK SECONDS RUNS GEAR DISTANCE FIGHTSBACK(0/1) [full|brief] [names]: each rotation's damage, above and below 20%.
use std::{collections::BTreeMap, sync::Arc};
use wanderdelve_combat::{sim::{SimSetup, SimStrategy, run_seed, simulate}, typical::Typical};
use wanderdelve_rules::{combat::{Build, Class, base_line}, rotation};
struct Out { heal: BTreeMap<String, f64>, maxh: f64, dps: f64, by: BTreeMap<String, f64>, uses: BTreeMap<String, f64>, idle: f64, taken: f64 }
fn class(p: &str) -> Arc<Class> {
    let mut c: Class = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).expect("a class");
    c.with_builtins(); Arc::new(c)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let (level, pack, secs, runs) = (n(2) as i64, n(3) as i64, n(4), n(5) as u64);
    let brief = a.get(9).is_some_and(|x| x == "brief");
    let mut first = 0.0;
    let target = std::env::var("SPEC").unwrap_or("destroyer".into());
    let file = std::env::var("CLASS").unwrap_or("warrior".into());
    let talents: BTreeMap<String,String> = std::env::var("TALENTS").ok().map(|t| serde_json::from_str(&t).unwrap()).unwrap_or_default();
    let cs = ["main", "low"].map(|k| class(&format!("{}/{k}/stock-system/records/classes/{file}.json", a[1])));
    let rs = ["main", "low"].map(|k| rotation::read(format!("{}/{k}/rot/rotations/{file}.json", a[1])).expect("rotations"));
    let mut lines = vec![];
    let mut jobs = vec![];
    let mut setups = BTreeMap::new();
    for (i, r) in rs[0].rotations.iter().enumerate() {
        if let Some(only) = a.get(10) && !only.split(',').any(|o| o == r.name) { continue; }
        if r.spec != target { continue; }
        for k in 0..2usize {
            let c = cs[k].clone();
            let b = Build { specialization: target.clone(), talents: talents.clone() };
            let s = SimSetup { build: c.allowed(&b, level), class: c, level, pack, distance: n(7), fights_back: n(8) > 0.0,
                typical: Typical { quality: if a[6] == "worn" { "".into() } else { a[6].split('+').next().unwrap().into() }, levels: a[6].split_once('+').map_or(0, |x| x.1.parse().unwrap()), focus: std::env::var("FOCUS").ok().filter(|f| !f.is_empty()).map(|f| f.split(',').map(|x| (format!("{x}Rating"), 1.0)).collect()).unwrap_or_default(), ..Default::default() }, ..Default::default() };
            let st = SimStrategy { name: r.name.clone(), rotation: Some(rs[k].rotations[i].clone()), auto_attack: Some(true), before: std::env::var("BEFORE").ok().filter(|b| !b.is_empty()).map(|b| b.split(',').map(String::from).collect()).unwrap_or_default(), ..Default::default() };
            setups.insert((i, k), (s, st));
            for x in 0..runs { jobs.push((i, k, x)); }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: BTreeMap<(usize, usize), Vec<wanderdelve_combat::sim::SimResult>> = BTreeMap::new();
    let parts: Vec<_> = std::thread::scope(|sc| (0..std::thread::available_parallelism().unwrap().get()).map(|_| sc.spawn(|| { let mut o = vec![]; loop {
        let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if j >= jobs.len() { return o; }
        let (i, k, x) = jobs[j]; let (s, st) = &setups[&(i, k)]; o.push((i, k, simulate(s, st, secs, run_seed(x, secs)))); } })).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect());
    for (i, k, f) in parts { done.entry((i, k)).or_default().push(f); }
    for (i, r) in rs[0].rotations.iter().enumerate() {
        if let Some(only) = a.get(10) && !only.split(',').any(|o| o == r.name) { continue; }
        if r.spec != target { continue; }
        let o: Vec<Out> = (0..2).map(|k| {
            let mut o = Out { heal: BTreeMap::new(), maxh: 0.0, dps: 0.0, by: BTreeMap::new(), uses: BTreeMap::new(), idle: 0.0, taken: 0.0 };
            let f = done.remove(&(i, k)).unwrap();
            for f in f {
                assert!(f.rotation_err.is_empty(), "{}: {}", r.name, f.rotation_err);
                let m = 1.0 / runs as f64;
                o.dps += f.dps() * m;
                for (k, v) in &f.by_ability { *o.by.entry(k.clone()).or_default() += v * m / secs; }
                for (k, v) in &f.uses { *o.uses.entry(k.clone()).or_default() += *v as f64 * m * 60.0 / secs; }
                for (k, v) in &f.healing { *o.heal.entry(k.clone()).or_default() += v * m; } o.maxh += f.max_health * m;
                o.idle += f.idle.values().sum::<f64>() * m / secs; o.taken += f.taken / f.max_health / secs * m;
            }
            o
        }).collect();
        let t = 1.0 / (0.8 / o[0].dps + 0.2 / o[1].dps);
        if lines.is_empty() { first = t; }
        lines.push((r.name.clone(), t));
        println!("{:16} {t:8.1}  {:5.1}%  high {:7.1} low {:7.1} idle {:3.0}%/{:3.0}% taken {:.5}", r.name, t / first * 100.0, o[0].dps, o[1].dps, o[0].idle * 100.0, o[1].idle * 100.0, o[0].taken);
        for (k, v) in &o[0].heal { let u = o[0].uses.get(k).copied().unwrap_or(0.0) * secs / 60.0; if u > 0.0 { println!("heal {k} {:.1} per use, {:.1}% of own max health {:.0}", v / u, v / u / o[0].maxh * 100.0, o[0].maxh); } }
        if !brief { for x in &o { println!("     {}", x.by.iter().map(|(k, v)| format!("{k} {:.0}% ({:.1}/min)", v / x.dps * 100.0, x.uses.get(k).unwrap_or(&0.0))).collect::<Vec<_>>().join(", ")); } }
    }
    println!("base line at {level}: {:.1}", base_line(level).dps);
}
