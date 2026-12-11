//! Problem reports players file from play: what kind, what they said, where they were and what
//! the game was doing, a screenshot of the world, and when the host marked it done.

use rusqlite::{OptionalExtension, Row, params};

use crate::{Result, Saves};

/// A report as it's filed, and as it's read back, but for its screenshot.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    /// 0 till it's filed.
    pub id: i64,
    /// When it was filed and marked done, as the server writes times.
    pub filed_at: String,
    pub done_at: Option<String>,
    /// Who filed it, by name, and the character they played, if they were playing one.
    pub player: String,
    pub character: Option<i64>,
    /// One of the kinds the app offers, as `bug` or `world`.
    pub kind: String,
    pub note: String,
    /// The app's build, and the World and its release.
    pub build: String,
    pub world: String,
    pub release: String,
    /// Where they were, which way they faced, the camera and their target, as the app says them.
    pub place: String,
    pub facing: f64,
    pub camera: String,
    pub target: String,
    /// The app's recent warnings and errors, a line each.
    pub log: String,
    /// Whether it has a screenshot.
    pub screenshot: bool,
}

const COLUMNS: &str = "id, filed_at, done_at, player, character_id, kind, note, build, world, release_hash,
    place, facing, camera, target, log, screenshot IS NOT NULL";

fn report(r: &Row) -> rusqlite::Result<Report> {
    Ok(Report {
        id: r.get(0)?,
        filed_at: r.get(1)?,
        done_at: r.get(2)?,
        player: r.get(3)?,
        character: r.get(4)?,
        kind: r.get(5)?,
        note: r.get(6)?,
        build: r.get(7)?,
        world: r.get(8)?,
        release: r.get(9)?,
        place: r.get(10)?,
        facing: r.get(11)?,
        camera: r.get(12)?,
        target: r.get(13)?,
        log: r.get(14)?,
        screenshot: r.get(15)?,
    })
}

impl Saves {
    /// Files `report`, with `screenshot`, a JPEG, if there's one: its id.
    pub fn file_report(&self, report: &Report, screenshot: Option<&[u8]>) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO problem_reports (filed_at, player, character_id, kind, note, build, world,
                release_hash, place, facing, camera, target, log, screenshot)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                report.filed_at,
                report.player,
                report.character,
                report.kind,
                report.note,
                report.build,
                report.world,
                report.release,
                report.place,
                report.facing,
                report.camera,
                report.target,
                report.log,
                screenshot,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Every report, those not done first, newest first in each.
    pub fn reports(&self) -> Result<Vec<Report>> {
        let mut q = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM problem_reports
            ORDER BY done_at IS NOT NULL, id DESC"
        ))?;
        let rows = q.query_map([], report)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// How many reports player `player` filed since `since`, a time as the server writes them.
    pub fn reports_since(&self, player: &str, since: &str) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM problem_reports WHERE player = ?1 AND filed_at >= ?2",
            params![player, since],
            |r| r.get(0),
        )?)
    }

    /// Report `id`'s screenshot, a JPEG, if it has one.
    pub fn report_screenshot(&self, id: i64) -> Result<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT screenshot FROM problem_reports WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Marks report `id` done as of `at`, or not done with None.
    pub fn set_report_done(&self, id: i64, at: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE problem_reports SET done_at = ?2 WHERE id = ?1",
            params![id, at],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filed(saves: &Saves, player: &str, at: &str, note: &str, shot: Option<&[u8]>) -> i64 {
        let report = Report {
            filed_at: at.into(),
            player: player.into(),
            character: None,
            kind: "bug".into(),
            note: note.into(),
            build: "abc123".into(),
            world: "testbed".into(),
            place: "main 1.0 2.0 3.0".into(),
            facing: 1.5,
            log: "WARN a thing\nERROR another".into(),
            ..Report::default()
        };
        saves.file_report(&report, shot).unwrap()
    }

    #[test]
    fn reports_are_filed_listed_open_first_and_marked_done() {
        let saves = Saves::in_memory().unwrap();
        let first = filed(
            &saves,
            "Nev",
            "2026-12-10T10:00:00Z",
            "fell through",
            Some(b"jpeg"),
        );
        let second = filed(&saves, "Ada", "2026-12-10T11:00:00Z", "no window", None);

        let listed = saves.reports().unwrap();
        assert_eq!(listed.iter().map(|r| r.id).collect::<Vec<_>>(), [second, first]);
        let one = &listed[1];
        assert_eq!(
            (one.note.as_str(), one.place.as_str(), one.facing, one.screenshot),
            ("fell through", "main 1.0 2.0 3.0", 1.5, true)
        );
        assert!(!listed[0].screenshot);
        assert_eq!(
            saves.report_screenshot(first).unwrap().as_deref(),
            Some(&b"jpeg"[..])
        );
        assert_eq!(saves.report_screenshot(second).unwrap(), None);
        assert_eq!(saves.report_screenshot(99).unwrap(), None);

        // Done ones go after the rest.
        saves
            .set_report_done(second, Some("2026-12-10T12:00:00Z"))
            .unwrap();
        let listed = saves.reports().unwrap();
        assert_eq!(listed.iter().map(|r| r.id).collect::<Vec<_>>(), [first, second]);
        assert_eq!(listed[1].done_at.as_deref(), Some("2026-12-10T12:00:00Z"));
        saves.set_report_done(second, None).unwrap();
        assert_eq!(saves.reports().unwrap()[0].id, second);
    }

    #[test]
    fn a_players_reports_are_counted_since_a_time() {
        let saves = Saves::in_memory().unwrap();
        filed(&saves, "Nev", "2026-12-10T10:00:00Z", "one", None);
        filed(&saves, "Nev", "2026-12-10T11:30:00Z", "two", None);
        filed(&saves, "Ada", "2026-12-10T11:40:00Z", "hers", None);
        assert_eq!(saves.reports_since("Nev", "2026-12-10T11:00:00Z").unwrap(), 1);
        assert_eq!(saves.reports_since("Nev", "2026-12-10T09:00:00Z").unwrap(), 2);
    }
}
