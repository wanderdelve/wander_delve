//! Reporting a problem from play: the window or `/bug` asks, and the report goes with where you
//! are and what the app knew then.

use wanderdelve_protocol::create::ProblemReport;
use wanderdelve_world::source::Source;

use crate::Shared;
use crate::character_keys::Store;
use crate::problem_reports::Filer;

use super::session::Session;

impl Session {
    /// The Report a problem window, a report `/bug` asked for, and one on its way.
    pub(super) fn report_problems(&mut self, ctx: &egui::Context, shared: &mut Shared) {
        let asked = match self.log.report.take() {
            Some(note) if note.trim().is_empty() => {
                self.reports.open = true;
                None
            }
            Some(note) => Some(("bug".to_string(), note)),
            None => None,
        };
        if let Some((kind, note)) = self.reports.window(ctx).or(asked) {
            if self.reports.busy() {
                self.log.add("Your last report is still on its way.", "error", "");
            } else {
                let report = self.report(kind, note);
                self.reports.file(shared, report);
            }
        }
        let kept = self.keys.kept().cloned();
        let host = self.host.as_ref();
        let said = self.reports.poll(ctx, shared, || filer(kept, host));
        if let Some((line, kind)) = said {
            self.log.add(line, kind, "");
        }
    }

    /// A report of `kind` saying `note`, with what the app knows now.
    fn report(&self, kind: String, note: String) -> ProblemReport {
        let (world, release) = match self.source.as_deref() {
            Some(Source::Package(world)) => {
                let version = world
                    .set
                    .get(&world.slug)
                    .map(|m| m.manifest.version.to_string())
                    .unwrap_or_default();
                (world.slug.clone(), format!("{} {version}", world.slug))
            }
            Some(source @ Source::Files(_)) => {
                let name = source
                    .settings()
                    .ok()
                    .flatten()
                    .and_then(|s| s.get("name")?.as_str().map(str::to_string))
                    .unwrap_or_default();
                (name, "files".into())
            }
            None => Default::default(),
        };
        let (place, facing, camera) = match &self.walking {
            Some(w) => {
                let [x, y, z] = w.walker.at;
                (
                    format!("{} {x:.1} {y:.1} {z:.1}", w.continent),
                    w.walker.yaw,
                    format!(
                        "swung {:.2} pitch {:.2} distance {:.1}",
                        w.rig.swung, w.rig.pitch, w.rig.distance
                    ),
                )
            }
            None => Default::default(),
        };
        let target = self
            .scene
            .you
            .as_ref()
            .filter(|you| you.target != 0)
            .map(|you| match self.scene.unit(you.target) {
                Some(unit) => format!("{} ({})", unit.name, you.target),
                None => you.target.to_string(),
            })
            .unwrap_or_default();
        ProblemReport {
            kind,
            note,
            character: self.keys.kept().map(|(_, _, id)| *id),
            build: wanderdelve_source::written::build().to_string(),
            world,
            release,
            place,
            facing,
            camera,
            target,
            log: crate::recent_log::recent(),
            screenshot: String::new(),
        }
    }
}

/// What files a report for the character kept as `kept`: on its server, or on `host`, the app's
/// own, playing alone.
fn filer(kept: Option<(Store, String, i64)>, host: Option<&crate::solo::Host>) -> Result<Filer, String> {
    let Some((store, player, _)) = kept else {
        return Err("only a player's character can send reports".into());
    };
    match store {
        Store::Server { addr, pins, who } => Ok(Box::new(move |report| {
            crate::net::file_report(&addr, &pins, &player, who.as_ref(), &report)
        })),
        Store::Alone => match host {
            Some(host) => Ok(host.filer(&player)),
            None => Err("the game has stopped".into()),
        },
    }
}
