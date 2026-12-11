//! Balance scenarios are sims with the bands their medians have to fall in, so a change that
//! moves combat off its curves fails. The smoke set (scenarios/smoke) runs with the normal tests;
//! the balance command runs a whole matrix on demand.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{Config, Summary, many, summarize};

/// A sim and its bands.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Scenario {
    pub name: String,
    pub sim: Config,
    pub runs: usize,
    /// The lowest and highest each measure's median can be, by measure (measure()).
    pub bands: BTreeMap<String, [f64; 2]>,
    #[serde(skip)]
    dir: PathBuf,
}

/// Reads every scenario file (*.json) in a folder, in name order.
pub fn read_scenarios(dir: &Path) -> Result<Vec<Scenario>, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut sc: Scenario = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if sc.name.is_empty() {
            sc.name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        sc.dir = dir.to_path_buf();
        out.push(sc);
    }
    Ok(out)
}

/// How a scenario came out against its bands.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub name: String,
    pub summary: Summary,
    /// Each banded measure's median.
    pub measures: BTreeMap<String, f64>,
    /// What fell outside its band, as words.
    pub missed: Vec<String>,
}

impl Scenario {
    /// Sims the scenario and sets its medians against its bands.
    pub fn run(&self, seed: u64) -> Result<Outcome, String> {
        let s = self
            .sim
            .clone()
            .setup(&self.dir)
            .map_err(|e| format!("{}: {e}", self.name))?;
        let runs = many(&s, self.runs.max(1), seed).map_err(|e| format!("{}: {e}", self.name))?;
        let mut out = Outcome {
            name: self.name.clone(),
            summary: summarize(&runs),
            ..Outcome::default()
        };
        for (key, band) in &self.bands {
            let Some(v) = measure(&out.summary, key) else {
                return Err(format!("{}: there's no measure {key:?}", self.name));
            };
            out.measures.insert(key.clone(), v);
            if v < band[0] || v > band[1] {
                out.missed
                    .push(format!("{key} {v:.3}, outside {:.3} to {:.3}", band[0], band[1]));
            }
        }
        Ok(out)
    }
}

/// One of a summary's numbers, by name: timeToKill, healthLost (a share), deaths (the share of
/// characters that died), dps, kills, killsPerMinute, pullsPerHour, threatLost, or
/// "<resource> spent", each a median.
pub fn measure(sum: &Summary, key: &str) -> Option<f64> {
    Some(match key {
        "timeToKill" => sum.time_to_kill.median,
        "healthLost" => sum.health_lost.median,
        "deaths" => sum.member_deaths,
        "dps" => sum.dps.median,
        "kills" => sum.kills.median,
        "killsPerMinute" => sum.kills_per_minute.median,
        "pullsPerHour" => sum.pulls_per_hour.median,
        "threatLost" => sum.threat_losses.median,
        _ => {
            let resource = key.strip_suffix(" spent")?;
            sum.spent.get(resource).map_or(0.0, |s| s.median)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
    }

    /// The smoke set: a few scenarios that run with every test run, failing when combat drifts
    /// off their bands. The balance command runs the whole matrix.
    #[test]
    fn smoke_scenarios_stay_in_their_bands() {
        let scenarios = read_scenarios(&here("scenarios/smoke")).expect("the smoke set");
        assert!(scenarios.len() >= 4);
        let mut missed = Vec::new();
        for sc in &scenarios {
            let out = sc.run(1).expect("a scenario");
            if !out.missed.is_empty() {
                missed.push(format!("{}: {}", sc.name, out.missed.join("; ")));
            }
        }
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }

    #[test]
    fn scenarios_say_whats_out_of_band() {
        let dir = std::env::temp_dir().join(format!("wanderdelve-scenarios-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let world = here("testdata/world");
        let write = |name: &str, body: &str| {
            let body = body.replace("WORLD", &world.to_string_lossy());
            std::fs::write(dir.join(name), body).expect("a file");
        };
        write(
            "a.json",
            r#"{"sim": {"world": "WORLD", "class": "adventur", "level": 1, "creature": "stock-creatures:boar"}, "runs": 2, "bands": {"timeToKill": [0, 1], "energy spent": [0, 1e6]}}"#,
        );
        write(
            "b.json",
            r#"{"sim": {"world": "WORLD", "class": "adventur", "level": 1, "creature": "stock-creatures:boar"}, "runs": 1, "bands": {"luck": [0, 1]}}"#,
        );
        let scenarios = read_scenarios(&dir).expect("scenarios");
        assert_eq!(scenarios.len(), 2);
        assert_eq!(scenarios[0].name, "a");
        let out = scenarios[0].run(1).expect("an outcome");
        assert_eq!(out.missed.len(), 1, "{:?}", out.missed);
        assert!(out.missed[0].starts_with("timeToKill"));
        assert!(out.measures["energy spent"] > 0.0);
        let err = scenarios[1].run(1).expect_err("an unknown measure");
        assert!(err.contains("luck"), "{err}");
        for key in [
            "healthLost",
            "deaths",
            "dps",
            "kills",
            "killsPerMinute",
            "pullsPerHour",
            "threatLost",
        ] {
            assert!(measure(&Summary::default(), key).is_some(), "no measure {key}");
        }
        write("c.json", "{");
        assert!(read_scenarios(&dir).is_err(), "read a broken scenario");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
